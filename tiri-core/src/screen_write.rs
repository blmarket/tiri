use crate::format::bytes::cstr_suffix;
use crate::format::bytes::format_message_with;
use crate::format_draw::format_draw;
use crate::grid::view::{
    grid_view_clear, grid_view_clear_history, grid_view_delete_cells, grid_view_delete_lines,
    grid_view_delete_lines_region, grid_view_get_cell, grid_view_insert_cells,
    grid_view_insert_lines, grid_view_insert_lines_region, grid_view_scroll_region_down,
    grid_view_scroll_region_up, grid_view_set_cell, grid_view_set_cells, grid_view_set_padding,
};
use crate::grid::{
    grid_cells_equal, grid_clear_history, grid_default_cell, grid_get_cell, grid_get_line,
    grid_get_line_mut,
};
use crate::log::{fatalx, log_bytes, log_debug, log_get_level};
use crate::options::options_get_number;
use crate::options::OptionsScope;
use crate::screen::{
    screen_alternate_off, screen_alternate_on, screen_check_selection, screen_mode_display,
    screen_reset_tabs, screen_select_cell,
};
use crate::shared::abi::ssize_t;
use crate::shared::abi::{size_t, u_char, u_int, u_short};
use crate::shared::borders::{
    CELL_BORDERS, CELL_LD, CELL_LR, CELL_LU, CELL_RD, CELL_RU, CELL_UD, CELL_ULD, CELL_URD,
    SIMPLE_BORDERS,
};
use crate::shared::display::visible_range;
use crate::shared::grid::{
    GRID_ATTR_CHARSET, GRID_ATTR_DIM, GRID_ATTR_REVERSE, GRID_FLAG_CLEARED, GRID_FLAG_EXTENDED,
    GRID_FLAG_NOPALETTE, GRID_FLAG_PADDING, GRID_FLAG_SELECTED, GRID_FLAG_TAB, GRID_HISTORY,
    GRID_LINE_EXTENDED, GRID_LINE_OSC133_FLAGS, GRID_LINE_WRAPPED, grid, grid_cell, utf8_data,
};
use crate::shared::layout::box_lines;
use crate::shared::limits::UINT_MAX;
use crate::shared::menu::menu;
use crate::shared::pane::window_pane;
use crate::shared::screen::{
    screen, EXTENDED_KEY_MODES, MODE_CURSOR, MODE_INSERT, MODE_KEYS_EXTENDED, MODE_ORIGIN,
    MODE_SYNC, MODE_WRAP,
};
use crate::shared::screen_write::{screen_write_citem, screen_write_cline, screen_write_items, CLEAR};
use crate::shared::screen_write::{screen_write_ctx, screen_write_init_ctx_cb, WriteTarget};
use crate::shared::tty::{tty_command_data, tty_ctx, tty_ctx_redraw_cb, tty_ctx_set_client_cb};
use crate::shared::tty::{
    TTY_CTX_CELL_INVALIDATE, TTY_CTX_INVISIBLE_PANES, TTY_CTX_OVERLAY_SYNC, TTY_CTX_PANE_OBSCURED,
    TTY_CTX_SYNC, TTY_CTX_WRAPPED,
};
use crate::shared::utf8::{UTF8_DONE, UTF8_MORE};
use crate::text::utf8::{utf8_append, utf8_copy, utf8_fromcstr_vec, utf8_open, utf8_set};
use crate::text::utf8_combined::{
    hanguljamo_check_state, utf8_has_zwj, utf8_is_hangul_filler, utf8_is_vs, utf8_is_zwj,
    utf8_should_combine,
};
use crate::tty::{tty_acs_double_borders, tty_acs_heavy_borders, tty_acs_rounded_borders};
use crate::tty::{tty_write, TtyCmd};
use crate::window_pane::WindowPane;
use crate::window_visible::window_position_is_visible;
use std::ffi::CStr;

pub const PADDED_BORDERS: &[u8; 13] = b"             ";
pub const SCREEN_WRITE_SYNC: ::core::ffi::c_int = 0x1 as ::core::ffi::c_int;
pub const SCREEN_WRITE_OBSCURED: ::core::ffi::c_int = 0x2 as ::core::ffi::c_int;
pub const SCREEN_WRITE_CHECKED_IF_OBSCURED: ::core::ffi::c_int = 0x4 as ::core::ffi::c_int;
/// The pending item, borrowed through its field so the screen stays usable.
fn screen_write_current_item(
    item: &mut Option<Box<screen_write_citem>>,
) -> &mut screen_write_citem {
    item.as_deref_mut().expect("active screen write context")
}
fn screen_write_set_cursor(
    ctx: &mut screen_write_ctx,
    mut cx: ::core::ffi::c_int,
    mut cy: ::core::ffi::c_int,
) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let wp = write_pane;
    if cx != -(1 as ::core::ffi::c_int)
        && cx as u_int == ctx.with_screen(|s| s.cx)
        && cy != -(1 as ::core::ffi::c_int)
        && cy as u_int == ctx.with_screen(|s| s.cy)
    {
        return;
    }
    if cx != -(1 as ::core::ffi::c_int) {
        if cx as u_int > ctx.with_screen(|s| s.grid().sx) {
            cx = ctx.with_screen(|s| s.grid().sx.wrapping_sub(1 as u_int)) as ::core::ffi::c_int;
        }
        ctx.with_screen_mut(|s| s.cx = cx as u_int);
    }
    if cy != -(1 as ::core::ffi::c_int) {
        if cy as u_int > ctx.with_screen(|s| s.grid().sy.wrapping_sub(1 as u_int)) {
            cy = ctx.with_screen(|s| s.grid().sy.wrapping_sub(1 as u_int)) as ::core::ffi::c_int;
        }
        ctx.with_screen_mut(|s| s.cy = cy as u_int);
    }
    if wp.is_none() {
        return;
    }
    wp.expect("write pane").schedule_offset_update();
}
fn screen_write_redraw_cb(
    observer: &std::rc::Weak<std::cell::RefCell<window_pane>>,
) -> tty_ctx_redraw_cb {
    let observer = observer.clone();
    Some(Box::new(move |_| {
        if let Some(owner) = observer.upgrade() {
            use crate::window_pane::WindowPane;
            owner.request_redraw(false);
        }
    }))
}
fn screen_write_set_client_cb(
    observer: &std::rc::Weak<std::cell::RefCell<window_pane>>,
) -> tty_ctx_set_client_cb {
    use crate::server_client::Client;
    let observer = observer.clone();
    Some(Box::new(move |ttyctx, client| {
        let Some(pane) = observer.upgrade() else {
            return 0;
        };
        client.prepare_pane_render(ttyctx, &pane)
    }))
}

fn screen_write_pane_is_obscured(ctx: &mut screen_write_ctx) -> ::core::ffi::c_int {
    let Some(pane) = ctx.wp.upgrade() else {
        return 0;
    };
    if ctx.flags & SCREEN_WRITE_CHECKED_IF_OBSCURED == 0 {
        ctx.flags |= SCREEN_WRITE_CHECKED_IF_OBSCURED;
        if pane.is_obscured() {
            ctx.flags |= SCREEN_WRITE_OBSCURED;
        }
    }
    (ctx.flags & SCREEN_WRITE_OBSCURED != 0) as i32
}
fn screen_write_should_draw_lines(ctx: &mut screen_write_ctx, y: u_int, ny: u_int) -> i32 {
    let (synchronized, height) = ctx.with_screen(|s| (s.mode & MODE_SYNC != 0, s.grid().sy));
    match ctx.wp.upgrade() {
        Some(pane) => pane.should_draw_rows(synchronized, y, ny, height) as i32,
        None => (!synchronized) as i32,
    }
}
fn screen_write_should_draw_line(ctx: &mut screen_write_ctx, mut y: u_int) -> ::core::ffi::c_int {
    screen_write_should_draw_lines(ctx, y, 1 as u_int)
}
pub(crate) fn screen_write_initctx(
    ctx: &mut screen_write_ctx,
    ttyctx: &mut tty_ctx,
    mut is_sync: ::core::ffi::c_int,
    mut check_obscured: ::core::ffi::c_int,
) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    *ttyctx = tty_ctx::default();
    ttyctx.pane = ctx.wp.clone();
    ttyctx.sx = ctx.with_screen(|s| s.grid().sx);
    ttyctx.sy = ctx.with_screen(|s| s.grid().sy);
    ttyctx.ocx = ctx.with_screen(|s| s.cx);
    ttyctx.ocy = ctx.with_screen(|s| s.cy);
    ttyctx.orlower = ctx.with_screen(|s| s.rlower);
    ttyctx.orupper = ctx.with_screen(|s| s.rupper);
    if check_obscured != 0 && screen_write_pane_is_obscured(ctx) != 0 {
        ttyctx.flags |= TTY_CTX_PANE_OBSCURED;
    }
    ttyctx.style_ctx.defaults = grid_default_cell;
    ttyctx.style_ctx.hyperlinks = ctx.with_screen(|s| s.hyperlinks.clone());
    if let Some(callback) = ctx.init_ctx_cb.as_mut() {
        callback(ttyctx);
        if let Some((fg, bg)) = ttyctx
            .style_ctx
            .palette
            .with_palette(|palette| palette.map(|palette| (palette.fg, palette.bg)))
        {
            if ttyctx.style_ctx.defaults.fg == 8 as ::core::ffi::c_int {
                ttyctx.style_ctx.defaults.fg = fg;
            }
            if ttyctx.style_ctx.defaults.bg == 8 as ::core::ffi::c_int {
                ttyctx.style_ctx.defaults.bg = bg;
            }
        }
    } else {
        ttyctx.redraw_cb = screen_write_redraw_cb(&ctx.wp);
        if let Some(write_pane_value) = write_pane {
            (ttyctx.style_ctx.defaults, ttyctx.style_ctx.dim) = write_pane_value.default_colours();
            ttyctx.style_ctx.palette =
                crate::shared::tty::PaletteSource::Pane(std::rc::Rc::downgrade(write_pane_value));
            ttyctx.set_client_cb = screen_write_set_client_cb(&ctx.wp);
        }
    }
    if !ctx.flags & SCREEN_WRITE_SYNC != 0 {
        if write_pane.is_some_and(|pane| pane.draws_inactive_screen()) {
            ttyctx.flags |= TTY_CTX_SYNC;
        } else {
            if write_pane.is_none() {
                ttyctx.flags |= TTY_CTX_OVERLAY_SYNC;
            }
            if is_sync != 0 {
                ttyctx.flags |= TTY_CTX_SYNC;
            }
        }
        tty_write(TtyCmd::SyncStart, ttyctx);
        ctx.flags |= SCREEN_WRITE_SYNC;
    }
}
pub fn screen_write_make_list(s: &mut screen) {
    if s.grid().sy == 0 {
        fatalx(|out| out.write_all(b"xcalloc: zero size"));
    }
    let rows = (0..s.grid().sy)
        .map(|_| screen_write_cline::default())
        .collect::<Vec<_>>()
        .into_boxed_slice();
    s.write_list = Some(rows);
}
pub fn screen_write_free_list(s: &mut screen) {
    s.write_list
        .take()
        .expect("screen write rows are initialized");
}

fn screen_write_init(target: WriteTarget<'_>) -> screen_write_ctx<'_> {
    let mut ctx = screen_write_ctx {
        target,
        wp: std::rc::Weak::new(),
        flags: 0,
        init_ctx_cb: None,
        item: Some(Box::default()),
        scrolled: 0,
        bg: 8,
    };
    ctx.with_screen_mut(|s| {
        if s.write_list.is_none() {
            screen_write_make_list(s);
        }
    });
    ctx
}
/// Start writing `s`, a screen other than the pane's base screen, such as a
/// mode's: the pane observes the write for redraw and terminal output. Stop
/// before replacing that screen, changing modes, or logically destroying the
/// pane; the context does not own the pane.
pub fn screen_write_start_pane<'s>(
    pane_owner: &std::rc::Rc<std::cell::RefCell<window_pane>>,
    s: &'s mut screen,
) -> screen_write_ctx<'s> {
    screen_write_observe(pane_owner, screen_write_init(WriteTarget::Screen(s)))
}
/// Start writing a pane's base screen. The screen stays in the pane, so code
/// the write reaches sees it as it is; when `observed`, the pane also observes
/// the write as in [`screen_write_start_pane`].
pub fn screen_write_start_base(
    pane_owner: &std::rc::Rc<std::cell::RefCell<window_pane>>,
    observed: bool,
) -> screen_write_ctx<'static> {
    let ctx = screen_write_init(WriteTarget::PaneBase(pane_owner.clone()));
    if observed {
        screen_write_observe(pane_owner, ctx)
    } else {
        screen_write_logged(ctx)
    }
}
/// Start a second write on the screen `outer` writes, observed by `pane_owner`.
pub fn screen_write_start_beside<'a>(
    outer: &'a mut screen_write_ctx<'_>,
    pane_owner: &std::rc::Rc<std::cell::RefCell<window_pane>>,
) -> screen_write_ctx<'a> {
    let target = match &mut outer.target {
        WriteTarget::Screen(screen) => WriteTarget::Screen(screen),
        WriteTarget::PaneBase(pane) => WriteTarget::PaneBase(pane.clone()),
    };
    screen_write_observe(pane_owner, screen_write_init(target))
}
fn screen_write_observe<'s>(
    pane_owner: &std::rc::Rc<std::cell::RefCell<window_pane>>,
    mut ctx: screen_write_ctx<'s>,
) -> screen_write_ctx<'s> {
    ctx.wp = std::rc::Rc::downgrade(pane_owner);
    if log_get_level() != 0 {
        let (_, _, x, y) = pane_owner.geometry();
        log_debug(format_args!(
            "screen_write_start_pane: size {}x{}, pane %{} (at {},{})",
            ctx.with_screen(|s| s.grid().sx),
            ctx.with_screen(|s| s.grid().sy),
            pane_owner.id(),
            x,
            y
        ));
    }
    ctx
}
pub fn screen_write_start_callback(
    s: &mut screen,
    cb: screen_write_init_ctx_cb,
) -> screen_write_ctx<'_> {
    let mut ctx = screen_write_init(WriteTarget::Screen(s));
    ctx.init_ctx_cb = cb;
    if log_get_level() != 0 as ::core::ffi::c_int {
        log_debug(format_args!(
            "{}: size {}x{}, with callback",
            "screen_write_start_callback",
            ctx.with_screen(|s| s.grid().sx),
            ctx.with_screen(|s| s.grid().sy)
        ));
    }
    ctx
}
pub fn screen_write_start(s: &mut screen) -> screen_write_ctx<'_> {
    screen_write_logged(screen_write_init(WriteTarget::Screen(s)))
}
fn screen_write_logged(ctx: screen_write_ctx<'_>) -> screen_write_ctx<'_> {
    if log_get_level() != 0 as ::core::ffi::c_int {
        log_debug(format_args!(
            "{}: size {}x{}, no pane",
            "screen_write_start",
            ctx.with_screen(|s| s.grid().sx),
            ctx.with_screen(|s| s.grid().sy)
        ));
    }
    ctx
}
/// Flush pending output and end the write, releasing the screen borrow.
pub fn screen_write_stop(mut ctx: screen_write_ctx<'_>) {
    screen_write_collect_end(&mut ctx);
    screen_write_collect_flush(&mut ctx, 0 as ::core::ffi::c_int, "screen_write_stop");
    ctx.item.take().expect("active screen write context");
}
pub fn screen_write_reset(ctx: &mut screen_write_ctx) {
    ctx.with_screen_mut(|s| screen_reset_tabs(&mut *s));
    screen_write_scrollregion(
        ctx,
        0 as u_int,
        ctx.with_screen(|s| s.grid().sy.wrapping_sub(1 as u_int)),
    );
    ctx.with_screen_mut(|s| s.mode = MODE_CURSOR | MODE_WRAP);
    if OptionsScope::GlobalServer.with_local(|oo| options_get_number(oo, c"extended-keys"))
        == 2 as ::core::ffi::c_longlong
    {
        ctx.with_screen_mut(|s| s.mode = s.mode & !EXTENDED_KEY_MODES | MODE_KEYS_EXTENDED);
    }
    screen_write_clearscreen(ctx, 8 as u_int);
    screen_write_set_cursor(ctx, 0 as ::core::ffi::c_int, 0 as ::core::ffi::c_int);
}
pub fn screen_write_putc(ctx: &mut screen_write_ctx, gcp: &grid_cell, ch: u_char) {
    let mut gc = *gcp;
    utf8_set(&mut gc.data, ch);
    screen_write_cell(ctx, &gc);
}
/// Measure literal C-string bytes using the screen's display-width rules.
pub fn screen_write_strlen(msg: &CStr) -> size_t {
    let bytes = msg.to_bytes();
    let mut offset = 0;
    let mut size: size_t = 0;
    let mut ud = utf8_data::default();
    while let Some(&byte) = bytes.get(offset) {
        if byte > 0x7f && utf8_open(&mut ud, byte) == UTF8_MORE {
            offset += 1;
            if bytes.len() - offset < ud.size as usize - 1 {
                break;
            }
            let more = loop {
                let more = utf8_append(&mut ud, bytes[offset]);
                offset += 1;
                if more != UTF8_MORE {
                    break more;
                }
            };
            if more == UTF8_DONE {
                size = size.wrapping_add(ud.width as usize);
            }
        } else {
            if byte == b'\t' || (0x20..0x7f).contains(&byte) {
                size = size.wrapping_add(1);
            }
            offset += 1;
        }
    }
    size
}
pub fn screen_write_text(
    ctx: &mut screen_write_ctx,
    mut cx: u_int,
    mut width: u_int,
    mut lines: u_int,
    mut more: ::core::ffi::c_int,
    gcp: &grid_cell,
    write: impl FnOnce(&mut dyn std::io::Write) -> std::io::Result<()>,
) -> ::core::ffi::c_int {
    let mut cy: u_int = ctx.with_screen(|s| s.cy);
    let mut i: u_int = 0;
    let mut end: u_int = 0;
    let mut next: u_int = 0;
    let mut idx: u_int = 0 as u_int;
    let mut at: u_int = 0;
    let mut left: u_int = 0;
    let mut gc = *gcp;
    let cells = {
        let tmp = format_message_with(write);
        utf8_fromcstr_vec(tmp.as_c_str())
    };
    left = cx
        .wrapping_add(width)
        .wrapping_sub(ctx.with_screen(|s| s.cx));
    loop {
        at = 0 as u_int;
        end = idx;
        while cells[end as usize].size as ::core::ffi::c_int != 0 as ::core::ffi::c_int {
            if cells[end as usize].size as ::core::ffi::c_int == 1 as ::core::ffi::c_int
                && cells[end as usize].data[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                    == '\n' as i32
            {
                break;
            }
            if at.wrapping_add(cells[end as usize].width as u_int) > left {
                break;
            }
            at = at.wrapping_add(cells[end as usize].width as u_int);
            end = end.wrapping_add(1);
        }
        if cells[end as usize].size as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
            next = end;
        } else if cells[end as usize].size as ::core::ffi::c_int == 1 as ::core::ffi::c_int
            && cells[end as usize].data[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                == '\n' as i32
            || (cells[end as usize].size as ::core::ffi::c_int == 1 as ::core::ffi::c_int
                && cells[end as usize].data[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                    == ' ' as i32)
        {
            next = end.wrapping_add(1 as u_int);
        } else {
            i = end;
            while i > idx {
                if cells[i as usize].size as ::core::ffi::c_int == 1 as ::core::ffi::c_int
                    && cells[i as usize].data[0 as ::core::ffi::c_int as usize]
                        as ::core::ffi::c_int
                        == ' ' as i32
                {
                    break;
                }
                i = i.wrapping_sub(1);
            }
            if i != idx {
                next = i.wrapping_add(1 as u_int);
                end = i;
            } else {
                next = end;
            }
        }
        i = idx;
        while i < end {
            gc.data = utf8_copy(&cells[i as usize]);
            screen_write_cell(ctx, &gc);
            i = i.wrapping_add(1);
        }
        idx = next;
        if ctx.with_screen(|s| s.cy) == cy.wrapping_add(lines).wrapping_sub(1 as u_int)
            || cells[idx as usize].size as ::core::ffi::c_int == 0 as ::core::ffi::c_int
        {
            break;
        }
        screen_write_cursormove(
            ctx,
            cx as ::core::ffi::c_int,
            ctx.with_screen(|s| s.cy.wrapping_add(1 as u_int)) as ::core::ffi::c_int,
            0 as ::core::ffi::c_int,
        );
        left = width;
    }
    if ctx.with_screen(|s| s.cy) == cy.wrapping_add(lines).wrapping_sub(1 as u_int)
        && (more == 0 || ctx.with_screen(|s| s.cx) == cx.wrapping_add(width))
        || cells[idx as usize].size as ::core::ffi::c_int != 0 as ::core::ffi::c_int
    {
        return 0 as ::core::ffi::c_int;
    }
    if more == 0 || ctx.with_screen(|s| s.cx) == cx.wrapping_add(width) {
        screen_write_cursormove(
            ctx,
            cx as ::core::ffi::c_int,
            ctx.with_screen(|s| s.cy.wrapping_add(1 as u_int)) as ::core::ffi::c_int,
            0 as ::core::ffi::c_int,
        );
    }
    1 as ::core::ffi::c_int
}

pub fn screen_write_puts(
    ctx: &mut screen_write_ctx,
    gcp: &grid_cell,
    write: impl FnOnce(&mut dyn std::io::Write) -> std::io::Result<()>,
) {
    screen_write_nputs(ctx, -1, gcp, write);
}
pub fn screen_write_nputs(
    ctx: &mut screen_write_ctx,
    maxlen: ssize_t,
    gcp: &grid_cell,
    write: impl FnOnce(&mut dyn std::io::Write) -> std::io::Result<()>,
) {
    let mut gc = *gcp;
    let mut size: size_t = 0;
    let msg = format_message_with(write);
    let bytes = msg.as_bytes();
    let mut offset = 0;
    while let Some(&byte) = bytes.get(offset) {
        if byte > 0x7f && utf8_open(&mut gc.data, byte) == UTF8_MORE {
            offset += 1;
            if bytes.len() - offset < gc.data.size as usize - 1 {
                break;
            }
            let more = loop {
                let more = utf8_append(&mut gc.data, bytes[offset]);
                offset += 1;
                if more != UTF8_MORE {
                    break more;
                }
            };
            if more != UTF8_DONE {
                continue;
            }
            if maxlen > 0 && size.wrapping_add(gc.data.width as usize) > maxlen as usize {
                while size < maxlen as usize {
                    screen_write_putc(ctx, &gc, b' ');
                    size = size.wrapping_add(1);
                }
                break;
            }
            size = size.wrapping_add(gc.data.width as usize);
            screen_write_cell(ctx, &gc);
        } else {
            if maxlen > 0 && size.wrapping_add(1) > maxlen as usize {
                break;
            }
            if byte == 1 {
                gc.attr ^= GRID_ATTR_CHARSET as u_short;
            } else if byte == b'\n' {
                screen_write_linefeed(ctx, 0, 8);
                screen_write_carriagereturn(ctx);
            } else if byte == b'\t' || (0x20..0x7f).contains(&byte) {
                size = size.wrapping_add(1);
                screen_write_putc(ctx, &gc, byte);
            }
            offset += 1;
        }
    }
}
pub fn screen_write_fast_copy(
    ctx: &mut screen_write_ctx,
    src: &screen,
    mut px: u_int,
    mut py: u_int,
    mut nx: u_int,
    mut ny: u_int,
) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut r = Vec::new();
    let wp = write_pane;
    let mut ttyctx = tty_ctx::default();
    let gd = src.grid();
    let mut gc: grid_cell = grid_cell {
        data: utf8_data {
            data: [0; 32],
            have: 0,
            size: 0,
            width: 0,
        },
        attr: 0,
        flags: 0,
        fg: 0,
        bg: 0,
        us: 0,
        link: 0,
    };
    let mut xx: u_int = 0;
    let mut yy: u_int = 0;
    let mut cx: u_int = ctx.with_screen(|s| s.cx);
    let mut cy: u_int = ctx.with_screen(|s| s.cy);
    let mut xoff: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    let mut yoff: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    if nx == 0 as u_int || ny == 0 as u_int {
        return;
    }
    if let Some(wp_value) = wp {
        xoff = wp_value.geometry().2;
        yoff = wp_value.geometry().3;
    }
    yy = py;
    while yy < py.wrapping_add(ny) {
        if yy >= gd.hsize.wrapping_add(gd.sy) {
            break;
        }
        ctx.with_screen_mut(|s| s.cx = cx);
        screen_write_initctx(
            ctx,
            &mut ttyctx,
            0 as ::core::ffi::c_int,
            0 as ::core::ffi::c_int,
        );
        WindowPane::visible_ranges(
            wp,
            (xoff as u_int).wrapping_add(ctx.with_screen(|s| s.cx)) as ::core::ffi::c_int,
            ctx.with_screen(|s| s.cy.wrapping_add(yoff as u_int)) as ::core::ffi::c_int,
            nx,
            &mut r,
        );
        xx = px;
        while xx < px.wrapping_add(nx) {
            let gl = grid_get_line(gd, yy);
            let screen_cellsize = ctx.with_screen(|s| grid_get_line(s.grid(), s.cy).cellsize);
            if xx >= gl.cellsize as u_int && ctx.with_screen(|s| s.cx) >= screen_cellsize as u_int {
                break;
            }
            grid_get_cell(gd, xx, yy, &mut gc);
            if xx.wrapping_add(gc.data.width as u_int) > px.wrapping_add(nx) {
                break;
            }
            let (screen_cx, screen_cy) = (ctx.with_screen(|s| s.cx), ctx.with_screen(|s| s.cy));
            ctx.with_screen_mut(|s| grid_view_set_cell(s.grid_mut(), screen_cx, screen_cy, &gc));
            if !window_position_is_visible(
                &r,
                (xoff as u_int).wrapping_add(ctx.with_screen(|s| s.cx)),
            ) {
                break;
            }
            ttyctx.flags &= TTY_CTX_OVERLAY_SYNC | TTY_CTX_SYNC;
            tty_write(TtyCmd::Cell(ctx, &gc), &mut ttyctx);
            ttyctx.ocx = ttyctx.ocx.wrapping_add(1);
            ctx.with_screen_mut(|s| s.cx = s.cx.wrapping_add(1));
            xx = xx.wrapping_add(1);
        }
        ctx.with_screen_mut(|s| s.cy = s.cy.wrapping_add(1));
        yy = yy.wrapping_add(1);
    }
    ctx.with_screen_mut(|s| s.cx = cx);
    ctx.with_screen_mut(|s| s.cy = cy);
}
fn screen_write_box_border_set(
    mut lines: box_lines,
    mut cell_type: ::core::ffi::c_int,
    gc: &mut grid_cell,
) {
    match lines as ::core::ffi::c_int {
        1 => {
            gc.attr = (gc.attr as ::core::ffi::c_int & !GRID_ATTR_CHARSET) as u_short;
            gc.data = utf8_copy(tty_acs_double_borders(cell_type));
        }
        2 => {
            gc.attr = (gc.attr as ::core::ffi::c_int & !GRID_ATTR_CHARSET) as u_short;
            gc.data = utf8_copy(tty_acs_heavy_borders(cell_type));
        }
        4 => {
            gc.attr = (gc.attr as ::core::ffi::c_int & !GRID_ATTR_CHARSET) as u_short;
            gc.data = utf8_copy(tty_acs_rounded_borders(cell_type));
        }
        3 => {
            gc.attr = (gc.attr as ::core::ffi::c_int & !GRID_ATTR_CHARSET) as u_short;
            utf8_set(&mut gc.data, SIMPLE_BORDERS[cell_type as usize]);
        }
        5 => {
            gc.attr = (gc.attr as ::core::ffi::c_int & !GRID_ATTR_CHARSET) as u_short;
            utf8_set(&mut gc.data, PADDED_BORDERS[cell_type as usize]);
        }
        0 | -1 => {
            gc.attr = (gc.attr as ::core::ffi::c_int | GRID_ATTR_CHARSET) as u_short;
            utf8_set(&mut gc.data, CELL_BORDERS[cell_type as usize]);
        }
        _ => {}
    };
}
pub fn screen_write_hline(
    ctx: &mut screen_write_ctx,
    mut nx: u_int,
    mut left: ::core::ffi::c_int,
    mut right: ::core::ffi::c_int,
    mut lines: box_lines,
    border_gc: Option<&grid_cell>,
) {
    let mut gc = border_gc.copied().unwrap_or(grid_default_cell);
    let mut cx: u_int = 0;
    let mut cy: u_int = 0;
    let mut i: u_int = 0;
    cx = ctx.with_screen(|s| s.cx);
    cy = ctx.with_screen(|s| s.cy);
    gc.attr = (gc.attr as ::core::ffi::c_int | GRID_ATTR_CHARSET) as u_short;
    if left != 0 {
        screen_write_box_border_set(lines, CELL_URD, &mut gc);
    } else {
        screen_write_box_border_set(lines, CELL_LR, &mut gc);
    }
    screen_write_cell(ctx, &gc);
    screen_write_box_border_set(lines, CELL_LR, &mut gc);
    i = 1 as u_int;
    while i < nx.wrapping_sub(1 as u_int) {
        screen_write_cell(ctx, &gc);
        i = i.wrapping_add(1);
    }
    if right != 0 {
        screen_write_box_border_set(lines, CELL_ULD, &mut gc);
    } else {
        screen_write_box_border_set(lines, CELL_LR, &mut gc);
    }
    screen_write_cell(ctx, &gc);
    screen_write_set_cursor(ctx, cx as ::core::ffi::c_int, cy as ::core::ffi::c_int);
}
pub fn screen_write_vline(ctx: &mut screen_write_ctx, mut ny: u_int, gcp: Option<&grid_cell>) {
    let mut gc = gcp.copied().unwrap_or(grid_default_cell);
    let mut cx: u_int = 0;
    let mut cy: u_int = 0;
    let mut i: u_int = 0;
    cx = ctx.with_screen(|s| s.cx);
    cy = ctx.with_screen(|s| s.cy);
    gc.attr = (gc.attr as ::core::ffi::c_int | GRID_ATTR_CHARSET) as u_short;
    screen_write_putc(ctx, &gc, ('x' as i32) as u_char);
    i = 1 as u_int;
    while i < ny.wrapping_sub(1 as u_int) {
        screen_write_set_cursor(
            ctx,
            cx as ::core::ffi::c_int,
            cy.wrapping_add(i) as ::core::ffi::c_int,
        );
        screen_write_putc(ctx, &gc, 'x' as i32 as u_char);
        i = i.wrapping_add(1);
    }
    screen_write_set_cursor(
        ctx,
        cx as ::core::ffi::c_int,
        cy.wrapping_add(ny).wrapping_sub(1 as u_int) as ::core::ffi::c_int,
    );
    screen_write_putc(ctx, &gc, ('x' as i32) as u_char);
    screen_write_set_cursor(ctx, cx as ::core::ffi::c_int, cy as ::core::ffi::c_int);
}
pub fn screen_write_menu(
    ctx: &mut screen_write_ctx,
    menu: &menu,
    choice: ::core::ffi::c_int,
    lines: box_lines,
    menu_gc: &grid_cell,
    border_gc: Option<&grid_cell>,
    choice_gc: &grid_cell,
) {
    let cx = ctx.with_screen(|s| s.cx);
    let cy = ctx.with_screen(|s| s.cy);
    let width = menu.width;
    let mut default_gc = *menu_gc;
    screen_write_box(
        ctx,
        width.wrapping_add(4),
        menu.count().wrapping_add(2),
        lines,
        border_gc,
        Some(menu.title.as_c_str()),
    );
    for (index, item) in menu.items.iter().enumerate() {
        let y = cy.wrapping_add(1).wrapping_add(index as u_int);
        let Some(name) = item.name.as_deref() else {
            screen_write_cursormove(ctx, cx as ::core::ffi::c_int, y as ::core::ffi::c_int, 0);
            screen_write_hline(ctx, width.wrapping_add(4), 1, 1, lines, border_gc);
            continue;
        };
        let disabled = name.to_bytes().first() == Some(&b'-');
        let gc = if choice >= 0 && index == choice as usize && !disabled {
            choice_gc
        } else {
            &default_gc
        };
        screen_write_cursormove(
            ctx,
            cx.wrapping_add(1) as ::core::ffi::c_int,
            y as ::core::ffi::c_int,
            0,
        );
        for _ in 0..width.wrapping_add(2) {
            screen_write_putc(ctx, gc, b' ');
        }
        screen_write_cursormove(
            ctx,
            cx.wrapping_add(2) as ::core::ffi::c_int,
            y as ::core::ffi::c_int,
            0,
        );
        if disabled {
            default_gc.attr |= GRID_ATTR_DIM as u_short;
            let name = cstr_suffix(name, 1);
            format_draw(ctx, &default_gc, width, name, None, 0);
            default_gc.attr &= !(GRID_ATTR_DIM as u_short);
        } else {
            format_draw(ctx, gc, width, name, None, 0);
        }
    }
    screen_write_set_cursor(ctx, cx as ::core::ffi::c_int, cy as ::core::ffi::c_int);
}
pub fn screen_write_box(
    ctx: &mut screen_write_ctx,
    mut nx: u_int,
    mut ny: u_int,
    mut lines: box_lines,
    gcp: Option<&grid_cell>,
    title: Option<&CStr>,
) {
    let mut gc = gcp.copied().unwrap_or(grid_default_cell);
    let mut cx: u_int = 0;
    let mut cy: u_int = 0;
    let mut i: u_int = 0;
    cx = ctx.with_screen(|s| s.cx);
    cy = ctx.with_screen(|s| s.cy);
    gc.attr = (gc.attr as ::core::ffi::c_int | GRID_ATTR_CHARSET) as u_short;
    gc.flags = (gc.flags as ::core::ffi::c_int | GRID_FLAG_NOPALETTE) as u_char;
    screen_write_box_border_set(lines, CELL_RD, &mut gc);
    screen_write_cell(ctx, &gc);
    screen_write_box_border_set(lines, CELL_LR, &mut gc);
    i = 1 as u_int;
    while i < nx.wrapping_sub(1 as u_int) {
        screen_write_cell(ctx, &gc);
        i = i.wrapping_add(1);
    }
    screen_write_box_border_set(lines, CELL_LD, &mut gc);
    screen_write_cell(ctx, &gc);
    screen_write_set_cursor(
        ctx,
        cx as ::core::ffi::c_int,
        cy.wrapping_add(ny).wrapping_sub(1 as u_int) as ::core::ffi::c_int,
    );
    screen_write_box_border_set(lines, CELL_RU, &mut gc);
    screen_write_cell(ctx, &gc);
    screen_write_box_border_set(lines, CELL_LR, &mut gc);
    i = 1 as u_int;
    while i < nx.wrapping_sub(1 as u_int) {
        screen_write_cell(ctx, &gc);
        i = i.wrapping_add(1);
    }
    screen_write_box_border_set(lines, CELL_LU, &mut gc);
    screen_write_cell(ctx, &gc);
    screen_write_box_border_set(lines, CELL_UD, &mut gc);
    i = 1 as u_int;
    while i < ny.wrapping_sub(1 as u_int) {
        screen_write_set_cursor(
            ctx,
            cx as ::core::ffi::c_int,
            cy.wrapping_add(i) as ::core::ffi::c_int,
        );
        screen_write_cell(ctx, &gc);
        screen_write_set_cursor(
            ctx,
            cx.wrapping_add(nx).wrapping_sub(1 as u_int) as ::core::ffi::c_int,
            cy.wrapping_add(i) as ::core::ffi::c_int,
        );
        screen_write_cell(ctx, &gc);
        i = i.wrapping_add(1);
    }
    if let Some(title) = title {
        gc.attr = (gc.attr as ::core::ffi::c_int & !GRID_ATTR_CHARSET) as u_short;
        screen_write_cursormove(
            ctx,
            cx.wrapping_add(2 as u_int) as ::core::ffi::c_int,
            cy as ::core::ffi::c_int,
            0 as ::core::ffi::c_int,
        );
        format_draw(
            ctx,
            &gc,
            nx.wrapping_sub(4 as u_int),
            title,
            None,
            0 as ::core::ffi::c_int,
        );
    }
    screen_write_set_cursor(ctx, cx as ::core::ffi::c_int, cy as ::core::ffi::c_int);
}
pub fn screen_write_preview(
    ctx: &mut screen_write_ctx,
    src: &screen,
    mut nx: u_int,
    mut ny: u_int,
) {
    let mut gc: grid_cell = grid_cell {
        data: utf8_data {
            data: [0; 32],
            have: 0,
            size: 0,
            width: 0,
        },
        attr: 0,
        flags: 0,
        fg: 0,
        bg: 0,
        us: 0,
        link: 0,
    };
    let mut cx: u_int = 0;
    let mut cy: u_int = 0;
    let mut px: u_int = 0;
    let mut py: u_int = 0;
    cx = ctx.with_screen(|s| s.cx);
    cy = ctx.with_screen(|s| s.cy);
    if src.mode & MODE_CURSOR != 0 {
        px = src.cx;
        if px < nx.wrapping_div(3 as u_int) {
            px = 0 as u_int;
        } else {
            px = px.wrapping_sub(nx.wrapping_div(3 as u_int));
        }
        if px.wrapping_add(nx) > src.grid().sx {
            if nx > src.grid().sx {
                px = 0 as u_int;
            } else {
                px = src.grid().sx.wrapping_sub(nx);
            }
        }
        py = src.cy;
        if py < ny.wrapping_div(3 as u_int) {
            py = 0 as u_int;
        } else {
            py = py.wrapping_sub(ny.wrapping_div(3 as u_int));
        }
        if py.wrapping_add(ny) > src.grid().sy {
            if ny > src.grid().sy {
                py = 0 as u_int;
            } else {
                py = src.grid().sy.wrapping_sub(ny);
            }
        }
    } else {
        px = 0 as u_int;
        py = 0 as u_int;
    }
    screen_write_fast_copy(ctx, src, px, src.grid().hsize.wrapping_add(py), nx, ny);
    if src.mode & MODE_CURSOR != 0 {
        grid_view_get_cell(src.grid(), src.cx, src.cy, &mut gc);
        gc.attr = (gc.attr as ::core::ffi::c_int | GRID_ATTR_REVERSE) as u_short;
        screen_write_set_cursor(
            ctx,
            cx.wrapping_add(src.cx.wrapping_sub(px)) as ::core::ffi::c_int,
            cy.wrapping_add(src.cy.wrapping_sub(py)) as ::core::ffi::c_int,
        );
        screen_write_cell(ctx, &gc);
    }
}
pub fn screen_write_mode_set(ctx: &mut screen_write_ctx, mut mode: ::core::ffi::c_int) {
    ctx.with_screen_mut(|s| s.mode |= mode);
    if log_get_level() != 0 as ::core::ffi::c_int {
        log_debug(format_args!(
            "{}: {}",
            "screen_write_mode_set",
            screen_mode_display(mode)
        ));
    }
}
pub fn screen_write_mode_clear(ctx: &mut screen_write_ctx, mut mode: ::core::ffi::c_int) {
    ctx.with_screen_mut(|s| s.mode &= !mode);
    if log_get_level() != 0 as ::core::ffi::c_int {
        log_debug(format_args!(
            "{}: {}",
            "screen_write_mode_clear",
            screen_mode_display(mode)
        ));
    }
}
/// Leave the observing pane's sync mode; `ctx` is writing that pane's base
/// screen.
pub fn screen_write_end_sync(ctx: &mut screen_write_ctx) {
    let Some(pane) = ctx.wp.upgrade() else { return };
    if ctx.with_screen(|s| s.mode) & MODE_SYNC != 0 {
        screen_write_collect_flush(ctx, 0, "screen_write_end_sync");
    }
    pane.stop_sync();
}
pub fn screen_write_cursorup(ctx: &mut screen_write_ctx, mut ny: u_int) {
    let mut cx: u_int = ctx.with_screen(|s| s.cx);
    let mut cy: u_int = ctx.with_screen(|s| s.cy);
    if ny == 0 as u_int {
        ny = 1 as u_int;
    }
    if cy < ctx.with_screen(|s| s.rupper) {
        if ny > cy {
            ny = cy;
        }
    } else if ny > cy.wrapping_sub(ctx.with_screen(|s| s.rupper)) {
        ny = cy.wrapping_sub(ctx.with_screen(|s| s.rupper));
    }
    if cx == ctx.with_screen(|s| s.grid().sx) {
        cx = cx.wrapping_sub(1);
    }
    cy = cy.wrapping_sub(ny);
    screen_write_set_cursor(ctx, cx as ::core::ffi::c_int, cy as ::core::ffi::c_int);
}
pub fn screen_write_cursordown(ctx: &mut screen_write_ctx, mut ny: u_int) {
    let mut cx: u_int = ctx.with_screen(|s| s.cx);
    let mut cy: u_int = ctx.with_screen(|s| s.cy);
    if ny == 0 as u_int {
        ny = 1 as u_int;
    }
    if cy > ctx.with_screen(|s| s.rlower) {
        if ny > ctx.with_screen(|s| s.grid().sy.wrapping_sub(1 as u_int).wrapping_sub(cy)) {
            ny = ctx.with_screen(|s| s.grid().sy.wrapping_sub(1 as u_int).wrapping_sub(cy));
        }
    } else if ny > ctx.with_screen(|s| s.rlower.wrapping_sub(cy)) {
        ny = ctx.with_screen(|s| s.rlower.wrapping_sub(cy));
    }
    if cx == ctx.with_screen(|s| s.grid().sx) {
        cx = cx.wrapping_sub(1);
    } else if ny == 0 as u_int {
        return;
    }
    cy = cy.wrapping_add(ny);
    screen_write_set_cursor(ctx, cx as ::core::ffi::c_int, cy as ::core::ffi::c_int);
}
pub fn screen_write_cursorright(ctx: &mut screen_write_ctx, mut nx: u_int) {
    let mut cx: u_int = ctx.with_screen(|s| s.cx);
    let mut cy: u_int = ctx.with_screen(|s| s.cy);
    if nx == 0 as u_int {
        nx = 1 as u_int;
    }
    if nx > ctx.with_screen(|s| s.grid().sx.wrapping_sub(1 as u_int).wrapping_sub(cx)) {
        nx = ctx.with_screen(|s| s.grid().sx.wrapping_sub(1 as u_int).wrapping_sub(cx));
    }
    if nx == 0 as u_int {
        return;
    }
    cx = cx.wrapping_add(nx);
    screen_write_set_cursor(ctx, cx as ::core::ffi::c_int, cy as ::core::ffi::c_int);
}
pub fn screen_write_cursorleft(ctx: &mut screen_write_ctx, mut nx: u_int) {
    let mut cx: u_int = ctx.with_screen(|s| s.cx);
    let mut cy: u_int = ctx.with_screen(|s| s.cy);
    if nx == 0 as u_int {
        nx = 1 as u_int;
    }
    if nx > cx {
        nx = cx;
    }
    if nx == 0 as u_int {
        return;
    }
    cx = cx.wrapping_sub(nx);
    screen_write_set_cursor(ctx, cx as ::core::ffi::c_int, cy as ::core::ffi::c_int);
}
pub fn screen_write_backspace(ctx: &mut screen_write_ctx) {
    let mut cx: u_int = ctx.with_screen(|s| s.cx);
    let mut cy: u_int = ctx.with_screen(|s| s.cy);
    if cx == 0 as u_int {
        if cy == 0 as u_int {
            return;
        }
        let flags = ctx.with_screen(|s| {
            grid_get_line(
                s.grid(),
                s.grid().hsize.wrapping_add(cy).wrapping_sub(1 as u_int),
            )
            .flags
        });
        if flags as ::core::ffi::c_int & GRID_LINE_WRAPPED != 0 {
            cy = cy.wrapping_sub(1);
            cx = ctx.with_screen(|s| s.grid().sx.wrapping_sub(1 as u_int));
        }
    } else {
        cx = cx.wrapping_sub(1);
    }
    screen_write_set_cursor(ctx, cx as ::core::ffi::c_int, cy as ::core::ffi::c_int);
}
fn screen_write_cell_is_single(gc: &grid_cell) -> ::core::ffi::c_int {
    (gc.data.width == 1
        && gc.data.size == 1
        && gc.data.data[0] >= 0x20
        && gc.data.data[0] != 0x7f
        && gc.flags as ::core::ffi::c_int & (GRID_FLAG_CLEARED | GRID_FLAG_PADDING | GRID_FLAG_TAB)
            == 0) as ::core::ffi::c_int
}
pub(crate) fn screen_write_redraw_line(
    ctx: &mut screen_write_ctx,
    ttyctx: &mut tty_ctx,
    mut yy: u_int,
    r: &mut Vec<visible_range>,
) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let wp = write_pane;
    let mut gc: grid_cell = grid_cell {
        data: utf8_data {
            data: [0; 32],
            have: 0,
            size: 0,
            width: 0,
        },
        attr: 0,
        flags: 0,
        fg: 0,
        bg: 0,
        us: 0,
        link: 0,
    };
    let mut ngc: grid_cell = grid_cell {
        data: utf8_data {
            data: [0; 32],
            have: 0,
            size: 0,
            width: 0,
        },
        attr: 0,
        flags: 0,
        fg: 0,
        bg: 0,
        us: 0,
        link: 0,
    };
    let mut sx: u_int = ctx.with_screen(|s| s.grid().sx);
    let mut cx: u_int = 0;
    let mut i: u_int = 0;
    let mut xoff: ::core::ffi::c_int = wp.expect("write pane").geometry().2;
    let mut yoff: ::core::ffi::c_int = wp.expect("write pane").geometry().3;
    WindowPane::visible_ranges(
        wp,
        xoff,
        (yoff as u_int).wrapping_add(yy) as ::core::ffi::c_int,
        sx,
        r,
    );
    i = 0 as u_int;
    while (i as usize) < r.len() {
        let ri = &r[i as usize];
        if !(ri.nx == 0 as u_int) {
            cx = ri.px.wrapping_sub(xoff as u_int);
            if !(cx >= sx) {
                if cx.wrapping_add(ri.nx) > sx {
                    ttyctx.data = tty_command_data::Count(sx.wrapping_sub(cx));
                } else {
                    ttyctx.data = tty_command_data::Count(ri.nx);
                }
                if !(ttyctx.data.count() == 0 as u_int) {
                    ttyctx.ocx = cx;
                    ttyctx.ocy = yy;
                    if ttyctx.data.count() != 1 as u_int {
                        tty_write(TtyCmd::RedrawLine(ctx), ttyctx);
                    } else {
                        ctx.with_screen(|s| grid_view_get_cell(s.grid(), cx, yy, &mut gc));
                        if screen_write_cell_is_single(&gc) == 0 {
                            tty_write(TtyCmd::RedrawLine(ctx), ttyctx);
                        } else {
                            let cell =
                                if !(gc.flags as ::core::ffi::c_int) & GRID_FLAG_SELECTED != 0 {
                                    &gc
                                } else {
                                    if let Some(selected) =
                                        ctx.with_screen(|s| screen_select_cell(s, &gc))
                                    {
                                        ngc = selected;
                                    }
                                    &ngc
                                };
                            tty_write(TtyCmd::Cell(ctx, cell), ttyctx);
                        }
                    }
                }
            }
        }
        i = i.wrapping_add(1);
    }
}

fn screen_write_redraw_pane(ctx: &mut screen_write_ctx, ttyctx: &mut tty_ctx) {
    let mut r = Vec::new();
    let mut yy: u_int = 0;
    yy = 0 as u_int;
    while yy < ctx.with_screen(|s| s.grid().sy) {
        screen_write_redraw_line(ctx, ttyctx, yy, &mut r);
        yy = yy.wrapping_add(1);
    }
}
pub fn screen_write_alignmenttest(ctx: &mut screen_write_ctx) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut ttyctx = tty_ctx::default();
    let mut gc: grid_cell = grid_cell {
        data: utf8_data {
            data: [0; 32],
            have: 0,
            size: 0,
            width: 0,
        },
        attr: 0,
        flags: 0,
        fg: 0,
        bg: 0,
        us: 0,
        link: 0,
    };
    let mut xx: u_int = 0;
    let mut yy: u_int = 0;
    gc = grid_default_cell;
    utf8_set(&mut gc.data, 'E' as i32 as u_char);
    yy = 0 as u_int;
    while yy < ctx.with_screen(|s| s.grid().sy) {
        xx = 0 as u_int;
        while xx < ctx.with_screen(|s| s.grid().sx) {
            ctx.with_screen_mut(|s| grid_view_set_cell(&mut *(s.grid_mut()), xx, yy, &gc));
            xx = xx.wrapping_add(1);
        }
        yy = yy.wrapping_add(1);
    }
    screen_write_set_cursor(ctx, 0 as ::core::ffi::c_int, 0 as ::core::ffi::c_int);
    ctx.with_screen_mut(|s| s.rupper = 0 as u_int);
    ctx.with_screen_mut(|s| s.rlower = s.grid().sy.wrapping_sub(1 as u_int));
    screen_write_collect_clear(
        ctx,
        0 as u_int,
        ctx.with_screen(|s| s.grid().sy.wrapping_sub(1 as u_int)),
    );
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        1 as ::core::ffi::c_int,
        1 as ::core::ffi::c_int,
    );
    if screen_write_should_draw_lines(ctx, 0 as u_int, ctx.with_screen(|s| s.grid().sy)) == 0 {
        return;
    }
    if !ttyctx.flags & TTY_CTX_PANE_OBSCURED != 0 || write_pane.is_none() {
        tty_write(TtyCmd::AlignmentTest, &mut ttyctx);
        return;
    }
    screen_write_redraw_pane(ctx, &mut ttyctx);
}
pub fn screen_write_insertcharacter(ctx: &mut screen_write_ctx, mut nx: u_int, mut bg: u_int) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut r = Vec::new();
    let mut ttyctx = tty_ctx::default();
    if nx == 0 as u_int {
        nx = 1 as u_int;
    }
    if nx > ctx.with_screen(|s| s.grid().sx.wrapping_sub(s.cx)) {
        nx = ctx.with_screen(|s| s.grid().sx.wrapping_sub(s.cx));
    }
    if nx == 0 as u_int {
        return;
    }
    if ctx.with_screen(|s| s.cx) > ctx.with_screen(|s| s.grid().sx.wrapping_sub(1 as u_int)) {
        return;
    }
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        0 as ::core::ffi::c_int,
        1 as ::core::ffi::c_int,
    );
    ttyctx.bg = bg;
    let (screen_cx, screen_cy) = (ctx.with_screen(|s| s.cx), ctx.with_screen(|s| s.cy));
    ctx.with_screen_mut(|s| grid_view_insert_cells(s.grid_mut(), screen_cx, screen_cy, nx, bg));
    screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_insertcharacter");
    ttyctx.data = tty_command_data::Count(nx);
    if screen_write_should_draw_line(ctx, ctx.with_screen(|s| s.cy)) == 0 {
        return;
    }
    if !ttyctx.flags & TTY_CTX_PANE_OBSCURED != 0 || write_pane.is_none() {
        tty_write(TtyCmd::InsertCharacter(ctx), &mut ttyctx);
        return;
    }
    screen_write_redraw_line(ctx, &mut ttyctx, ctx.with_screen(|s| s.cy), &mut r);
}
pub fn screen_write_deletecharacter(ctx: &mut screen_write_ctx, mut nx: u_int, mut bg: u_int) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut r = Vec::new();
    let mut ttyctx = tty_ctx::default();
    if nx == 0 as u_int {
        nx = 1 as u_int;
    }
    if nx > ctx.with_screen(|s| s.grid().sx.wrapping_sub(s.cx)) {
        nx = ctx.with_screen(|s| s.grid().sx.wrapping_sub(s.cx));
    }
    if nx == 0 as u_int {
        return;
    }
    if ctx.with_screen(|s| s.cx) > ctx.with_screen(|s| s.grid().sx.wrapping_sub(1 as u_int)) {
        return;
    }
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        0 as ::core::ffi::c_int,
        1 as ::core::ffi::c_int,
    );
    ttyctx.bg = bg;
    let (screen_cx, screen_cy) = (ctx.with_screen(|s| s.cx), ctx.with_screen(|s| s.cy));
    ctx.with_screen_mut(|s| grid_view_delete_cells(s.grid_mut(), screen_cx, screen_cy, nx, bg));
    screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_deletecharacter");
    ttyctx.data = tty_command_data::Count(nx);
    if screen_write_should_draw_line(ctx, ctx.with_screen(|s| s.cy)) == 0 {
        return;
    }
    if !ttyctx.flags & TTY_CTX_PANE_OBSCURED != 0 || write_pane.is_none() {
        tty_write(TtyCmd::DeleteCharacter(ctx), &mut ttyctx);
        return;
    }
    screen_write_redraw_line(ctx, &mut ttyctx, ctx.with_screen(|s| s.cy), &mut r);
}
pub fn screen_write_clearcharacter(ctx: &mut screen_write_ctx, mut nx: u_int, mut bg: u_int) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut r = Vec::new();
    let mut ttyctx = tty_ctx::default();
    if nx == 0 as u_int {
        nx = 1 as u_int;
    }
    if nx > ctx.with_screen(|s| s.grid().sx.wrapping_sub(s.cx)) {
        nx = ctx.with_screen(|s| s.grid().sx.wrapping_sub(s.cx));
    }
    if nx == 0 as u_int {
        return;
    }
    if ctx.with_screen(|s| s.cx) > ctx.with_screen(|s| s.grid().sx.wrapping_sub(1 as u_int)) {
        return;
    }
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        0 as ::core::ffi::c_int,
        1 as ::core::ffi::c_int,
    );
    ttyctx.bg = bg;
    let (screen_cx, screen_cy) = (ctx.with_screen(|s| s.cx), ctx.with_screen(|s| s.cy));
    ctx.with_screen_mut(|s| {
        grid_view_clear(s.grid_mut(), screen_cx, screen_cy, nx, 1 as u_int, bg)
    });
    screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_clearcharacter");
    ttyctx.data = tty_command_data::Count(nx);
    if screen_write_should_draw_line(ctx, ctx.with_screen(|s| s.cy)) == 0 {
        return;
    }
    if !ttyctx.flags & TTY_CTX_PANE_OBSCURED != 0 || write_pane.is_none() {
        tty_write(TtyCmd::ClearCharacter, &mut ttyctx);
        return;
    }
    screen_write_redraw_line(ctx, &mut ttyctx, ctx.with_screen(|s| s.cy), &mut r);
}
pub fn screen_write_insertline(ctx: &mut screen_write_ctx, mut ny: u_int, mut bg: u_int) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut ttyctx = tty_ctx::default();
    let mut sy: u_int = ctx.with_screen(|s| s.grid().sy);
    if ny == 0 as u_int {
        ny = 1 as u_int;
    }
    if ctx.with_screen(|s| s.cy) < ctx.with_screen(|s| s.rupper)
        || ctx.with_screen(|s| s.cy) > ctx.with_screen(|s| s.rlower)
    {
        if ny > sy.wrapping_sub(ctx.with_screen(|s| s.cy)) {
            ny = sy.wrapping_sub(ctx.with_screen(|s| s.cy));
        }
        if ny == 0 as u_int {
            return;
        }
        screen_write_initctx(
            ctx,
            &mut ttyctx,
            1 as ::core::ffi::c_int,
            1 as ::core::ffi::c_int,
        );
        ttyctx.bg = bg;
        let screen_cy = ctx.with_screen(|s| s.cy);
        ctx.with_screen_mut(|s| grid_view_insert_lines(s.grid_mut(), screen_cy, ny, bg));
        screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_insertline");
        ttyctx.data = tty_command_data::Count(ny);
        if screen_write_should_draw_lines(
            ctx,
            ctx.with_screen(|s| s.cy),
            sy.wrapping_sub(ctx.with_screen(|s| s.cy)),
        ) == 0
        {
            return;
        }
        if !ttyctx.flags & TTY_CTX_PANE_OBSCURED != 0 || write_pane.is_none() {
            tty_write(TtyCmd::InsertLine(ctx), &mut ttyctx);
            return;
        }
        screen_write_redraw_pane(ctx, &mut ttyctx);
        return;
    }
    if ny > ctx.with_screen(|s| s.rlower.wrapping_add(1 as u_int).wrapping_sub(s.cy)) {
        ny = ctx.with_screen(|s| s.rlower.wrapping_add(1 as u_int).wrapping_sub(s.cy));
    }
    if ny == 0 as u_int {
        return;
    }
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        1 as ::core::ffi::c_int,
        1 as ::core::ffi::c_int,
    );
    ttyctx.bg = bg;
    if ctx.with_screen(|s| s.cy) < ctx.with_screen(|s| s.rupper)
        || ctx.with_screen(|s| s.cy) > ctx.with_screen(|s| s.rlower)
    {
        let screen_cy = ctx.with_screen(|s| s.cy);
        ctx.with_screen_mut(|s| grid_view_insert_lines(s.grid_mut(), screen_cy, ny, bg));
    } else {
        let (screen_cy, screen_rlower) = (ctx.with_screen(|s| s.cy), ctx.with_screen(|s| s.rlower));
        ctx.with_screen_mut(|s| {
            grid_view_insert_lines_region(s.grid_mut(), screen_rlower, screen_cy, ny, bg)
        });
    }
    screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_insertline");
    ttyctx.data = tty_command_data::Count(ny);
    if screen_write_should_draw_lines(
        ctx,
        ctx.with_screen(|s| s.cy),
        ctx.with_screen(|s| s.rlower.wrapping_add(1 as u_int).wrapping_sub(s.cy)),
    ) == 0
    {
        return;
    }
    if !ttyctx.flags & TTY_CTX_PANE_OBSCURED != 0 || write_pane.is_none() {
        tty_write(TtyCmd::InsertLine(ctx), &mut ttyctx);
        return;
    }
    screen_write_redraw_pane(ctx, &mut ttyctx);
}
pub fn screen_write_deleteline(ctx: &mut screen_write_ctx, mut ny: u_int, mut bg: u_int) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut ttyctx = tty_ctx::default();
    let mut sy: u_int = ctx.with_screen(|s| s.grid().sy);
    let mut ry: u_int = 0;
    if ny == 0 as u_int {
        ny = 1 as u_int;
    }
    if ctx.with_screen(|s| s.cy) < ctx.with_screen(|s| s.rupper)
        || ctx.with_screen(|s| s.cy) > ctx.with_screen(|s| s.rlower)
    {
        if ny > sy.wrapping_sub(ctx.with_screen(|s| s.cy)) {
            ny = sy.wrapping_sub(ctx.with_screen(|s| s.cy));
        }
        if ny == 0 as u_int {
            return;
        }
        screen_write_initctx(
            ctx,
            &mut ttyctx,
            1 as ::core::ffi::c_int,
            1 as ::core::ffi::c_int,
        );
        ttyctx.bg = bg;
        let screen_cy = ctx.with_screen(|s| s.cy);
        ctx.with_screen_mut(|s| grid_view_delete_lines(s.grid_mut(), screen_cy, ny, bg));
        screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_deleteline");
        ttyctx.data = tty_command_data::Count(ny);
        ry = ctx.with_screen(|s| s.rlower.wrapping_add(1 as u_int).wrapping_sub(s.rupper));
        if screen_write_should_draw_lines(ctx, ctx.with_screen(|s| s.rupper), ry) == 0 {
            return;
        }
        if !ttyctx.flags & TTY_CTX_PANE_OBSCURED != 0 || write_pane.is_none() {
            tty_write(TtyCmd::DeleteLine(ctx), &mut ttyctx);
            return;
        }
        screen_write_redraw_pane(ctx, &mut ttyctx);
        return;
    }
    ry = ctx.with_screen(|s| s.rlower.wrapping_add(1 as u_int).wrapping_sub(s.cy));
    if ny > ry {
        ny = ry;
    }
    if ny == 0 as u_int {
        return;
    }
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        1 as ::core::ffi::c_int,
        1 as ::core::ffi::c_int,
    );
    ttyctx.bg = bg;
    if ctx.with_screen(|s| s.cy) < ctx.with_screen(|s| s.rupper)
        || ctx.with_screen(|s| s.cy) > ctx.with_screen(|s| s.rlower)
    {
        let screen_cy = ctx.with_screen(|s| s.cy);
        ctx.with_screen_mut(|s| grid_view_delete_lines(s.grid_mut(), screen_cy, ny, bg));
    } else {
        let (screen_cy, screen_rlower) = (ctx.with_screen(|s| s.cy), ctx.with_screen(|s| s.rlower));
        ctx.with_screen_mut(|s| {
            grid_view_delete_lines_region(s.grid_mut(), screen_rlower, screen_cy, ny, bg)
        });
    }
    screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_deleteline");
    ttyctx.data = tty_command_data::Count(ny);
    if screen_write_should_draw_lines(ctx, ctx.with_screen(|s| s.cy), ry) == 0 {
        return;
    }
    if !ttyctx.flags & TTY_CTX_PANE_OBSCURED != 0 || write_pane.is_none() {
        tty_write(TtyCmd::DeleteLine(ctx), &mut ttyctx);
        return;
    }
    screen_write_redraw_pane(ctx, &mut ttyctx);
}
pub fn screen_write_clearline(ctx: &mut screen_write_ctx, mut bg: u_int) {
    let mut sx: u_int = ctx.with_screen(|s| s.grid().sx);
    let mut flags: u_int = 0;
    let (cellsize, line_flags, od) = ctx.with_screen(|s| {
        let gl = grid_get_line(s.grid(), s.grid().hsize.wrapping_add(s.cy));
        (gl.cellsize, gl.flags, gl.osc133_data)
    });
    if cellsize as ::core::ffi::c_int == 0 as ::core::ffi::c_int
        && (bg == 8 as u_int || bg == 9 as u_int)
    {
        return;
    }
    flags = (line_flags as ::core::ffi::c_int & GRID_LINE_OSC133_FLAGS) as u_int;
    let screen_cy = ctx.with_screen(|s| s.cy);
    ctx.with_screen_mut(|s| {
        grid_view_clear(s.grid_mut(), 0 as u_int, screen_cy, sx, 1 as u_int, bg)
    });
    let row = ctx.with_screen(|s| s.grid().hsize.wrapping_add(s.cy));
    ctx.with_screen_mut(|s| {
        let gl = grid_get_line_mut(s.grid_mut(), row);
        gl.flags = (gl.flags as u_int | flags) as u_short;
        gl.osc133_data = od;
    });
    screen_write_collect_clear(ctx, ctx.with_screen(|s| s.cy), 1 as u_int);
    let ci = screen_write_current_item(&mut ctx.item);
    ci.x = 0 as u_int;
    ci.used = sx;
    ci.type_0 = CLEAR;
    ci.bg = bg;
    let row = ctx.with_screen(|s| s.cy) as usize;
    let item = ctx.item.take().expect("active screen write context");
    ctx.with_screen_mut(|s| s.write_rows_mut()[row].items.push_back(item));
    ctx.item = Some(Box::default());
}
pub fn screen_write_clearendofline(ctx: &mut screen_write_ctx, mut bg: u_int) {
    let mut sx: u_int = ctx.with_screen(|s| s.grid().sx);
    if ctx.with_screen(|s| s.cx) == 0 as u_int {
        screen_write_clearline(ctx, bg);
        return;
    }
    let cellsize =
        ctx.with_screen(|s| grid_get_line(s.grid(), s.grid().hsize.wrapping_add(s.cy)).cellsize);
    if ctx.with_screen(|s| s.cx) > sx.wrapping_sub(1 as u_int)
        || ctx.with_screen(|s| s.cx) >= cellsize as u_int && (bg == 8 as u_int || bg == 9 as u_int)
    {
        return;
    }
    let (screen_cx, screen_cy) = (ctx.with_screen(|s| s.cx), ctx.with_screen(|s| s.cy));
    ctx.with_screen_mut(|s| {
        grid_view_clear(
            s.grid_mut(),
            screen_cx,
            screen_cy,
            sx.wrapping_sub(screen_cx),
            1 as u_int,
            bg,
        )
    });
    let ci = screen_write_current_item(&mut ctx.item);
    ci.x = screen_cx;
    ci.used = sx.wrapping_sub(screen_cx);
    ci.type_0 = CLEAR;
    ci.bg = bg;
    screen_write_collect_insert(ctx);
}
pub fn screen_write_clearstartofline(ctx: &mut screen_write_ctx, mut bg: u_int) {
    let mut sx: u_int = ctx.with_screen(|s| s.grid().sx);
    if ctx.with_screen(|s| s.cx) >= sx.wrapping_sub(1 as u_int) {
        screen_write_clearline(ctx, bg);
        return;
    }
    if ctx.with_screen(|s| s.cx) > sx.wrapping_sub(1 as u_int) {
        let screen_cy = ctx.with_screen(|s| s.cy);
        ctx.with_screen_mut(|s| {
            grid_view_clear(s.grid_mut(), 0 as u_int, screen_cy, sx, 1 as u_int, bg)
        });
    } else {
        let (screen_cx, screen_cy) = (ctx.with_screen(|s| s.cx), ctx.with_screen(|s| s.cy));
        ctx.with_screen_mut(|s| {
            grid_view_clear(
                s.grid_mut(),
                0 as u_int,
                screen_cy,
                screen_cx.wrapping_add(1 as u_int),
                1 as u_int,
                bg,
            )
        });
    }
    let used = ctx.with_screen(|s| s.cx.wrapping_add(1 as u_int));
    let ci = screen_write_current_item(&mut ctx.item);
    ci.x = 0 as u_int;
    ci.used = used;
    ci.type_0 = CLEAR;
    ci.bg = bg;
    screen_write_collect_insert(ctx);
}
pub fn screen_write_cursormove(
    ctx: &mut screen_write_ctx,
    mut px: ::core::ffi::c_int,
    mut py: ::core::ffi::c_int,
    mut origin: ::core::ffi::c_int,
) {
    if origin != 0
        && py != -(1 as ::core::ffi::c_int)
        && ctx.with_screen(|s| s.mode) & MODE_ORIGIN != 0
    {
        if py as u_int > ctx.with_screen(|s| s.rlower.wrapping_sub(s.rupper)) {
            py = ctx.with_screen(|s| s.rlower) as ::core::ffi::c_int;
        } else {
            py = (py as u_int).wrapping_add(ctx.with_screen(|s| s.rupper)) as ::core::ffi::c_int
                as ::core::ffi::c_int;
        }
    }
    if px != -(1 as ::core::ffi::c_int)
        && px as u_int > ctx.with_screen(|s| s.grid().sx.wrapping_sub(1 as u_int))
    {
        px = ctx.with_screen(|s| s.grid().sx.wrapping_sub(1 as u_int)) as ::core::ffi::c_int;
    }
    if py != -(1 as ::core::ffi::c_int)
        && py as u_int > ctx.with_screen(|s| s.grid().sy.wrapping_sub(1 as u_int))
    {
        py = ctx.with_screen(|s| s.grid().sy.wrapping_sub(1 as u_int)) as ::core::ffi::c_int;
    }
    log_debug(format_args!(
        "{}: from {},{} to {},{}",
        "screen_write_cursormove",
        { ctx.with_screen(|s| s.cx) },
        { ctx.with_screen(|s| s.cy) },
        (px) as u32,
        (py) as u32
    ));
    screen_write_set_cursor(ctx, px, py);
}
pub fn screen_write_reverseindex(ctx: &mut screen_write_ctx, mut bg: u_int) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut ttyctx = tty_ctx::default();
    let mut ry: u_int = 0;
    if ctx.with_screen(|s| s.cy) != ctx.with_screen(|s| s.rupper) {
        if ctx.with_screen(|s| s.cy) > 0 as u_int {
            screen_write_set_cursor(
                ctx,
                -(1 as ::core::ffi::c_int),
                ctx.with_screen(|s| s.cy.wrapping_sub(1 as u_int)) as ::core::ffi::c_int,
            );
        }
        return;
    }
    let (screen_rupper, screen_rlower) =
        (ctx.with_screen(|s| s.rupper), ctx.with_screen(|s| s.rlower));
    ctx.with_screen_mut(|s| {
        grid_view_scroll_region_down(s.grid_mut(), screen_rupper, screen_rlower, bg)
    });
    screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_reverseindex");
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        1 as ::core::ffi::c_int,
        1 as ::core::ffi::c_int,
    );
    ttyctx.bg = bg;
    ry = ctx.with_screen(|s| s.rlower.wrapping_add(1 as u_int).wrapping_sub(s.rupper));
    if screen_write_should_draw_lines(ctx, ctx.with_screen(|s| s.rupper), ry) == 0 {
        return;
    }
    if !ttyctx.flags & TTY_CTX_PANE_OBSCURED != 0 || write_pane.is_none() {
        tty_write(TtyCmd::ReverseIndex(ctx), &mut ttyctx);
        return;
    }
    screen_write_redraw_pane(ctx, &mut ttyctx);
}
pub fn screen_write_scrollregion(ctx: &mut screen_write_ctx, mut rupper: u_int, mut rlower: u_int) {
    if rupper > ctx.with_screen(|s| s.grid().sy.wrapping_sub(1 as u_int)) {
        rupper = ctx.with_screen(|s| s.grid().sy.wrapping_sub(1 as u_int));
    }
    if rlower > ctx.with_screen(|s| s.grid().sy.wrapping_sub(1 as u_int)) {
        rlower = ctx.with_screen(|s| s.grid().sy.wrapping_sub(1 as u_int));
    }
    if rupper >= rlower {
        return;
    }
    screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_scrollregion");
    screen_write_set_cursor(ctx, 0 as ::core::ffi::c_int, 0 as ::core::ffi::c_int);
    ctx.with_screen_mut(|s| s.rupper = rupper);
    ctx.with_screen_mut(|s| s.rlower = rlower);
}
pub fn screen_write_linefeed(
    ctx: &mut screen_write_ctx,
    mut wrapped: ::core::ffi::c_int,
    mut bg: u_int,
) {
    let mut rupper: u_int = ctx.with_screen(|s| s.rupper);
    let mut rlower: u_int = ctx.with_screen(|s| s.rlower);
    let row = ctx.with_screen(|s| s.grid().hsize.wrapping_add(s.cy));
    if wrapped != 0 {
        ctx.with_screen_mut(|s| {
            let gl = grid_get_line_mut(s.grid_mut(), row);
            gl.flags = (gl.flags as ::core::ffi::c_int | GRID_LINE_WRAPPED) as u_short;
        });
    }
    log_debug(format_args!(
        "{}: at {},{} (region {}-{})",
        "screen_write_linefeed",
        { ctx.with_screen(|s| s.cx) },
        { ctx.with_screen(|s| s.cy) },
        (rupper) as u32,
        (rlower) as u32
    ));
    if bg != ctx.bg {
        screen_write_collect_flush(ctx, 1 as ::core::ffi::c_int, "screen_write_linefeed");
        ctx.bg = bg;
    }
    if ctx.with_screen(|s| s.cy) != ctx.with_screen(|s| s.rlower) {
        if ctx.with_screen(|s| s.cy) < ctx.with_screen(|s| s.grid().sy.wrapping_sub(1 as u_int)) {
            screen_write_set_cursor(
                ctx,
                -(1 as ::core::ffi::c_int),
                ctx.with_screen(|s| s.cy.wrapping_add(1 as u_int)) as ::core::ffi::c_int,
            );
        }
        return;
    }
    let (screen_rupper, screen_rlower) =
        (ctx.with_screen(|s| s.rupper), ctx.with_screen(|s| s.rlower));
    let evicted = ctx.with_screen_mut(|s| {
        grid_view_scroll_region_up(s.grid_mut(), screen_rupper, screen_rlower, bg);
        s.scroll_images_up(screen_rupper, screen_rlower, 1)
    });
    screen_write_collect_scroll(ctx, bg);
    ctx.scrolled = ctx.scrolled.wrapping_add(1);
    for (outer_id, free) in evicted {
        let mode = if free { 'I' } else { 'i' };
        let seq = format!("\x1B_Ga=d,d={mode},i={outer_id},q=2\x1B\\");
        screen_write_image(
            ctx,
            crate::tty::ImageProtocol::Kitty,
            None,
            seq.as_bytes(),
        );
    }
}
pub fn screen_write_scrollup(ctx: &mut screen_write_ctx, mut lines: u_int, mut bg: u_int) {
    let mut i: u_int = 0;
    if lines == 0 as u_int {
        lines = 1 as u_int;
    } else if lines > ctx.with_screen(|s| s.rlower.wrapping_sub(s.rupper).wrapping_add(1 as u_int))
    {
        lines = ctx.with_screen(|s| s.rlower.wrapping_sub(s.rupper).wrapping_add(1 as u_int));
    }
    if bg != ctx.bg {
        screen_write_collect_flush(ctx, 1 as ::core::ffi::c_int, "screen_write_scrollup");
        ctx.bg = bg;
    }
    i = 0 as u_int;
    let mut evicted_all = Vec::new();
    while i < lines {
        let (screen_rupper, screen_rlower) =
            (ctx.with_screen(|s| s.rupper), ctx.with_screen(|s| s.rlower));
        let evicted = ctx.with_screen_mut(|s| {
            grid_view_scroll_region_up(s.grid_mut(), screen_rupper, screen_rlower, bg);
            s.scroll_images_up(screen_rupper, screen_rlower, 1)
        });
        evicted_all.extend(evicted);
        screen_write_collect_scroll(ctx, bg);
        i = i.wrapping_add(1);
    }
    ctx.scrolled = ctx.scrolled.wrapping_add(lines);
    for (outer_id, free) in evicted_all {
        let mode = if free { 'I' } else { 'i' };
        let seq = format!("\x1B_Ga=d,d={mode},i={outer_id},q=2\x1B\\");
        screen_write_image(
            ctx,
            crate::tty::ImageProtocol::Kitty,
            None,
            seq.as_bytes(),
        );
    }
}
pub fn screen_write_scrolldown(ctx: &mut screen_write_ctx, mut lines: u_int, mut bg: u_int) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut ttyctx = tty_ctx::default();
    let mut i: u_int = 0;
    let mut ry: u_int = 0;
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        1 as ::core::ffi::c_int,
        1 as ::core::ffi::c_int,
    );
    ttyctx.bg = bg;
    if lines == 0 as u_int {
        lines = 1 as u_int;
    } else if lines > ctx.with_screen(|s| s.rlower.wrapping_sub(s.rupper).wrapping_add(1 as u_int))
    {
        lines = ctx.with_screen(|s| s.rlower.wrapping_sub(s.rupper).wrapping_add(1 as u_int));
    }
    i = 0 as u_int;
    let mut evicted_all = Vec::new();
    while i < lines {
        let (screen_rupper, screen_rlower) =
            (ctx.with_screen(|s| s.rupper), ctx.with_screen(|s| s.rlower));
        let evicted = ctx.with_screen_mut(|s| {
            grid_view_scroll_region_down(s.grid_mut(), screen_rupper, screen_rlower, bg);
            s.scroll_images_down(screen_rupper, screen_rlower, 1)
        });
        evicted_all.extend(evicted);
        i = i.wrapping_add(1);
    }
    for (outer_id, free) in evicted_all {
        let mode = if free { 'I' } else { 'i' };
        let seq = format!("\x1B_Ga=d,d={mode},i={outer_id},q=2\x1B\\");
        screen_write_image(
            ctx,
            crate::tty::ImageProtocol::Kitty,
            None,
            seq.as_bytes(),
        );
    }
    screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_scrolldown");
    ttyctx.data = tty_command_data::Count(lines);
    ry = ctx.with_screen(|s| s.rlower.wrapping_add(1 as u_int).wrapping_sub(s.rupper));
    if screen_write_should_draw_lines(ctx, ctx.with_screen(|s| s.rupper), ry) == 0 {
        return;
    }
    if !ttyctx.flags & TTY_CTX_PANE_OBSCURED != 0 || write_pane.is_none() {
        tty_write(TtyCmd::ScrollDown(ctx), &mut ttyctx);
        return;
    }
    screen_write_redraw_pane(ctx, &mut ttyctx);
}
pub fn screen_write_carriagereturn(ctx: &mut screen_write_ctx) {
    screen_write_set_cursor(ctx, 0 as ::core::ffi::c_int, -(1 as ::core::ffi::c_int));
}
pub fn screen_write_clearendofscreen(ctx: &mut screen_write_ctx, mut bg: u_int) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut r = Vec::new();
    let mut ttyctx = tty_ctx::default();
    let mut sx: u_int = ctx.with_screen(|s| s.grid().sx);
    let mut sy: u_int = ctx.with_screen(|s| s.grid().sy);
    let mut y: u_int = 0;
    let mut i: u_int = 0;
    let mut xoff: u_int = 0;
    let mut yoff: u_int = 0;
    let mut ocx: u_int = 0;
    let mut ocy: u_int = 0;
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        1 as ::core::ffi::c_int,
        1 as ::core::ffi::c_int,
    );
    ttyctx.bg = bg;
    let (ed0_cx, ed0_cy) = ctx.with_screen(|s| (s.cx, s.cy));
    let evicted = ctx.with_screen_mut(|s| s.clear_images_from(ed0_cx, ed0_cy));
    for (outer_id, free) in evicted {
        let mode = if free { 'I' } else { 'i' };
        let seq = format!("\x1B_Ga=d,d={mode},i={outer_id},q=2\x1B\\");
        screen_write_image(
            ctx,
            crate::tty::ImageProtocol::Kitty,
            None,
            seq.as_bytes(),
        );
    }
    if ctx.with_screen(|s| s.cx) == 0 as u_int
        && ctx.with_screen(|s| s.cy) == 0 as u_int
        && ctx.with_screen(|s| s.grid().flags) & GRID_HISTORY != 0
        && write_pane.is_some()
        && options_get_number(
            &write_pane.expect("write pane").borrow_options_mut(),
            c"scroll-on-clear",
        ) != 0
    {
        ctx.with_screen_mut(|s| grid_view_clear_history(s.grid_mut(), bg));
    } else {
        if ctx.with_screen(|s| s.cx) <= sx.wrapping_sub(1 as u_int) {
            let (screen_cx, screen_cy) = (ctx.with_screen(|s| s.cx), ctx.with_screen(|s| s.cy));
            ctx.with_screen_mut(|s| {
                grid_view_clear(
                    s.grid_mut(),
                    screen_cx,
                    screen_cy,
                    sx.wrapping_sub(screen_cx),
                    1 as u_int,
                    bg,
                )
            });
        }
        let screen_cy = ctx.with_screen(|s| s.cy);
        ctx.with_screen_mut(|s| {
            grid_view_clear(
                s.grid_mut(),
                0 as u_int,
                screen_cy.wrapping_add(1 as u_int),
                sx,
                sy.wrapping_sub(screen_cy.wrapping_add(1 as u_int)),
                bg,
            )
        });
    }
    screen_write_collect_clear(
        ctx,
        ctx.with_screen(|s| s.cy.wrapping_add(1 as u_int)),
        sy.wrapping_sub(ctx.with_screen(|s| s.cy.wrapping_add(1 as u_int))),
    );
    screen_write_collect_flush(
        ctx,
        0 as ::core::ffi::c_int,
        "screen_write_clearendofscreen",
    );
    if screen_write_should_draw_lines(
        ctx,
        ctx.with_screen(|s| s.cy),
        sy.wrapping_sub(ctx.with_screen(|s| s.cy)),
    ) == 0
    {
        return;
    }
    if !ttyctx.flags & TTY_CTX_PANE_OBSCURED != 0 {
        tty_write(TtyCmd::ClearEndOfScreen, &mut ttyctx);
        return;
    }
    ocx = ctx.with_screen(|s| s.cx);
    ocy = ctx.with_screen(|s| s.cy);
    if let Some(write_pane_value) = write_pane {
        xoff = write_pane_value.geometry().2 as u_int;
        yoff = write_pane_value.geometry().3 as u_int;
    } else {
        xoff = 0 as u_int;
        yoff = 0 as u_int;
    }
    if ctx.with_screen(|s| s.cx) <= sx.wrapping_sub(1 as u_int) {
        WindowPane::visible_ranges(
            write_pane,
            xoff.wrapping_add(ctx.with_screen(|s| s.cx)) as ::core::ffi::c_int,
            yoff.wrapping_add(ctx.with_screen(|s| s.cy)) as ::core::ffi::c_int,
            sx.wrapping_sub(ctx.with_screen(|s| s.cx)),
            &mut r,
        );
        i = 0 as u_int;
        while (i as usize) < r.len() {
            let ri = &r[i as usize];
            if !(ri.nx == 0 as u_int) {
                screen_write_collect_insert_clear(ctx, ri.px.wrapping_sub(xoff), ri.nx, bg);
            }
            i = i.wrapping_add(1);
        }
    }
    y = ctx.with_screen(|s| s.cy.wrapping_add(1 as u_int));
    while y < sy {
        screen_write_set_cursor(ctx, 0 as ::core::ffi::c_int, y as ::core::ffi::c_int);
        WindowPane::visible_ranges(
            write_pane,
            xoff as ::core::ffi::c_int,
            yoff.wrapping_add(y) as ::core::ffi::c_int,
            sx,
            &mut r,
        );
        i = 0 as u_int;
        while (i as usize) < r.len() {
            let ri = &r[i as usize];
            if !(ri.nx == 0 as u_int) {
                screen_write_collect_insert_clear(ctx, ri.px.wrapping_sub(xoff), ri.nx, bg);
            }
            i = i.wrapping_add(1);
        }
        y = y.wrapping_add(1);
    }
    screen_write_set_cursor(ctx, ocx as ::core::ffi::c_int, ocy as ::core::ffi::c_int);
}
pub fn screen_write_clearstartofscreen(ctx: &mut screen_write_ctx, mut bg: u_int) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut r = Vec::new();
    let mut ttyctx = tty_ctx::default();
    let mut sx: u_int = ctx.with_screen(|s| s.grid().sx);
    let mut y: u_int = 0;
    let mut i: u_int = 0;
    let mut xoff: u_int = 0;
    let mut yoff: u_int = 0;
    let mut ocx: u_int = 0;
    let mut ocy: u_int = 0;
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        1 as ::core::ffi::c_int,
        1 as ::core::ffi::c_int,
    );
    ttyctx.bg = bg;
    let (ed1_cx, ed1_cy) = ctx.with_screen(|s| (s.cx, s.cy));
    let evicted = ctx.with_screen_mut(|s| s.clear_images_to(ed1_cx, ed1_cy));
    for (outer_id, free) in evicted {
        let mode = if free { 'I' } else { 'i' };
        let seq = format!("\x1B_Ga=d,d={mode},i={outer_id},q=2\x1B\\");
        screen_write_image(
            ctx,
            crate::tty::ImageProtocol::Kitty,
            None,
            seq.as_bytes(),
        );
    }
    if ctx.with_screen(|s| s.cy) > 0 as u_int {
        let screen_cy = ctx.with_screen(|s| s.cy);
        ctx.with_screen_mut(|s| {
            grid_view_clear(s.grid_mut(), 0 as u_int, 0 as u_int, sx, screen_cy, bg)
        });
    }
    if ctx.with_screen(|s| s.cx) > sx.wrapping_sub(1 as u_int) {
        let screen_cy = ctx.with_screen(|s| s.cy);
        ctx.with_screen_mut(|s| {
            grid_view_clear(s.grid_mut(), 0 as u_int, screen_cy, sx, 1 as u_int, bg)
        });
    } else {
        let (screen_cx, screen_cy) = (ctx.with_screen(|s| s.cx), ctx.with_screen(|s| s.cy));
        ctx.with_screen_mut(|s| {
            grid_view_clear(
                s.grid_mut(),
                0 as u_int,
                screen_cy,
                screen_cx.wrapping_add(1 as u_int),
                1 as u_int,
                bg,
            )
        });
    }
    screen_write_collect_clear(ctx, 0 as u_int, ctx.with_screen(|s| s.cy));
    screen_write_collect_flush(
        ctx,
        0 as ::core::ffi::c_int,
        "screen_write_clearstartofscreen",
    );
    if screen_write_should_draw_lines(
        ctx,
        0 as u_int,
        ctx.with_screen(|s| s.cy.wrapping_add(1 as u_int)),
    ) == 0
    {
        return;
    }
    if !ttyctx.flags & TTY_CTX_PANE_OBSCURED != 0 {
        tty_write(TtyCmd::ClearStartOfScreen, &mut ttyctx);
        return;
    }
    ocx = ctx.with_screen(|s| s.cx);
    ocy = ctx.with_screen(|s| s.cy);
    if let Some(write_pane_value) = write_pane {
        xoff = write_pane_value.geometry().2 as u_int;
        yoff = write_pane_value.geometry().3 as u_int;
    } else {
        xoff = 0 as u_int;
        yoff = 0 as u_int;
    }
    y = 0 as u_int;
    while y < ctx.with_screen(|s| s.cy) {
        screen_write_set_cursor(ctx, 0 as ::core::ffi::c_int, y as ::core::ffi::c_int);
        WindowPane::visible_ranges(
            write_pane,
            xoff as ::core::ffi::c_int,
            yoff.wrapping_add(y) as ::core::ffi::c_int,
            sx,
            &mut r,
        );
        i = 0 as u_int;
        while (i as usize) < r.len() {
            let ri = &r[i as usize];
            if !(ri.nx == 0 as u_int) {
                screen_write_collect_insert_clear(ctx, ri.px.wrapping_sub(xoff), ri.nx, bg);
            }
            i = i.wrapping_add(1);
        }
        y = y.wrapping_add(1);
    }
    screen_write_set_cursor(
        ctx,
        0 as ::core::ffi::c_int,
        ctx.with_screen(|s| s.cy) as ::core::ffi::c_int,
    );
    WindowPane::visible_ranges(
        write_pane,
        xoff as ::core::ffi::c_int,
        yoff.wrapping_add(ocy) as ::core::ffi::c_int,
        ctx.with_screen(|s| s.cx.wrapping_add(1 as u_int)),
        &mut r,
    );
    i = 0 as u_int;
    while (i as usize) < r.len() {
        let ri = &r[i as usize];
        if !(ri.nx == 0 as u_int) {
            screen_write_collect_insert_clear(ctx, ri.px.wrapping_sub(xoff), ri.nx, bg);
        }
        i = i.wrapping_add(1);
    }
    screen_write_set_cursor(ctx, ocx as ::core::ffi::c_int, ocy as ::core::ffi::c_int);
}
pub fn screen_write_clearscreen(ctx: &mut screen_write_ctx, mut bg: u_int) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut r = Vec::new();
    let mut ttyctx = tty_ctx::default();
    let mut sx: u_int = ctx.with_screen(|s| s.grid().sx);
    let mut sy: u_int = ctx.with_screen(|s| s.grid().sy);
    let mut y: u_int = 0;
    let mut i: u_int = 0;
    let mut xoff: u_int = 0;
    let mut yoff: u_int = 0;
    let mut ocx: u_int = 0;
    let mut ocy: u_int = 0;
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        1 as ::core::ffi::c_int,
        1 as ::core::ffi::c_int,
    );
    ttyctx.bg = bg;
    let kitty_ids = ctx.with_screen(screen::kitty_outer_ids);
    for outer_id in kitty_ids {
        let seq = format!("\x1B_Ga=d,d=I,i={outer_id},q=2\x1B\\");
        screen_write_image(
            ctx,
            crate::tty::ImageProtocol::Kitty,
            None,
            seq.as_bytes(),
        );
    }
    ctx.with_screen_mut(screen::clear_images);
    if ctx.with_screen(|s| s.grid().flags) & GRID_HISTORY != 0
        && write_pane.is_some()
        && options_get_number(
            &write_pane.expect("write pane").borrow_options_mut(),
            c"scroll-on-clear",
        ) != 0
    {
        ctx.with_screen_mut(|s| grid_view_clear_history(s.grid_mut(), bg));
    } else {
        ctx.with_screen_mut(|s| grid_view_clear(s.grid_mut(), 0 as u_int, 0 as u_int, sx, sy, bg));
    }
    screen_write_collect_clear(ctx, 0 as u_int, sy);
    if screen_write_should_draw_lines(ctx, 0 as u_int, sy) == 0 {
        return;
    }
    if !ttyctx.flags & TTY_CTX_PANE_OBSCURED != 0 {
        tty_write(TtyCmd::ClearScreen, &mut ttyctx);
        return;
    }
    ocx = ctx.with_screen(|s| s.cx);
    ocy = ctx.with_screen(|s| s.cy);
    if let Some(write_pane_value) = write_pane {
        xoff = write_pane_value.geometry().2 as u_int;
        yoff = write_pane_value.geometry().3 as u_int;
    } else {
        xoff = 0 as u_int;
        yoff = 0 as u_int;
    }
    y = 0 as u_int;
    while y < sy {
        screen_write_set_cursor(ctx, 0 as ::core::ffi::c_int, y as ::core::ffi::c_int);
        WindowPane::visible_ranges(
            write_pane,
            xoff as ::core::ffi::c_int,
            yoff.wrapping_add(y) as ::core::ffi::c_int,
            sx,
            &mut r,
        );
        i = 0 as u_int;
        while (i as usize) < r.len() {
            let ri = &r[i as usize];
            if !(ri.nx == 0 as u_int) {
                screen_write_collect_insert_clear(ctx, ri.px.wrapping_sub(xoff), ri.nx, bg);
            }
            i = i.wrapping_add(1);
        }
        y = y.wrapping_add(1);
    }
    screen_write_set_cursor(ctx, ocx as ::core::ffi::c_int, ocy as ::core::ffi::c_int);
}
pub fn screen_write_clearhistory(ctx: &mut screen_write_ctx) {
    ctx.with_screen_mut(|s| grid_clear_history(&mut *(s.grid_mut())));
}
pub fn screen_write_fullredraw(ctx: &mut screen_write_ctx) {
    let mut ttyctx = tty_ctx::default();
    screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_fullredraw");
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        1 as ::core::ffi::c_int,
        0 as ::core::ffi::c_int,
    );
    if let Some(redraw_cb) = &ttyctx.redraw_cb {
        redraw_cb(&ttyctx);
    }
}
fn screen_write_collect_trim(
    items: &mut screen_write_items,
    x: u_int,
    used: u_int,
) -> (usize, bool) {
    let mut wrapped = false;
    let sx = x;
    let ex = x.wrapping_add(used).wrapping_sub(1);
    let mut index = 0;
    while let Some(ci) = items.get_mut(index) {
        let csx = ci.x;
        let cex = csx.wrapping_add(ci.used).wrapping_sub(1);
        if cex < sx {
            index += 1;
        } else if csx > ex {
            return (index, wrapped);
        } else if csx >= sx && cex <= ex {
            if csx == 0 && ci.wrapped != 0 {
                wrapped = true;
            }
            items.remove(index).expect("linked write command");
        } else if csx < sx && cex >= sx && cex <= ex {
            ci.used = sx.wrapping_sub(csx);
            index += 1;
        } else if cex > ex && csx >= sx && csx <= ex {
            ci.x = ex.wrapping_add(1);
            ci.used = cex.wrapping_sub(ex);
            return (index, wrapped);
        } else {
            let mut right = Box::<screen_write_citem>::default();
            right.type_0 = ci.type_0;
            right.bg = ci.bg;
            right.gc = ci.gc;
            right.x = ex.wrapping_add(1);
            right.used = cex.wrapping_sub(ex);
            ci.used = sx.wrapping_sub(csx);
            items.insert(index + 1, right);
            return (index + 1, wrapped);
        }
    }
    (index, wrapped)
}
fn screen_write_collect_clear(ctx: &mut screen_write_ctx, mut y: u_int, mut n: u_int) {
    let mut i: u_int = 0;
    i = y;
    while i < y.wrapping_add(n) {
        ctx.with_screen_mut(|s| s.write_rows_mut()[i as usize].items.clear());
        i = i.wrapping_add(1);
    }
}
fn screen_write_collect_scroll(ctx: &mut screen_write_ctx, bg: u_int) {
    ctx.with_screen_mut(|s| screen_write_scroll_rows(s, bg));
}
fn screen_write_scroll_rows(s: &mut screen, bg: u_int) {
    log_debug(format_args!(
        "{}: at {},{} (region {}-{})",
        "screen_write_collect_scroll", s.cx, s.cy, s.rupper, s.rlower
    ));
    let width = s.grid().sx;
    let (first, last) = (s.rupper as usize, s.rlower as usize);
    let rows = &mut s.write_rows_mut()[first..=last];
    rows[0].items.clear();
    rows.rotate_left(1);
    let mut item = Box::<screen_write_citem>::default();
    item.x = 0;
    item.used = width;
    item.type_0 = CLEAR;
    item.bg = bg;
    rows.last_mut()
        .expect("scroll region has at least one row")
        .items
        .push_back(item);
}
fn screen_write_collect_flush_scrolled(ctx: &mut screen_write_ctx) -> ::core::ffi::c_int {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let wp = write_pane;
    let mut ttyctx = tty_ctx::default();
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        1 as ::core::ffi::c_int,
        1 as ::core::ffi::c_int,
    );
    if ttyctx.flags & TTY_CTX_PANE_OBSCURED != 0 && wp.is_some() {
        screen_write_redraw_pane(ctx, &mut ttyctx);
        return 0 as ::core::ffi::c_int;
    }
    if let Some(pane) = wp.filter(|pane| pane.scrollbar_visible() && pane.scrollbar_overlay()) {
        pane.request_redraw(false);
        return 0 as ::core::ffi::c_int;
    }
    log_debug(format_args!(
        "{}: scrolled {} (region {}-{})",
        "screen_write_collect_flush_scrolled",
        { ctx.scrolled },
        { ctx.with_screen(|s| s.rupper) },
        { ctx.with_screen(|s| s.rlower) }
    ));
    if ctx.scrolled > ctx.with_screen(|s| s.rlower.wrapping_sub(s.rupper).wrapping_add(1 as u_int))
    {
        ctx.scrolled =
            ctx.with_screen(|s| s.rlower.wrapping_sub(s.rupper).wrapping_add(1 as u_int));
    }
    if let Some(pane) = wp {
        let pane_bottom = (pane.geometry().3 as u_int).wrapping_add(pane.geometry().1);
        let window_sy = pane.window_size().1;
        if pane_bottom > window_sy {
            ttyctx.orlower = ttyctx
                .orlower
                .wrapping_sub(pane_bottom.wrapping_sub(window_sy));
        }
    }
    ttyctx.data = tty_command_data::Count(ctx.scrolled);
    ttyctx.bg = ctx.bg;
    tty_write(TtyCmd::ScrollUp(ctx), &mut ttyctx);
    if wp.is_some() {
        write_pane_owner
            .as_ref()
            .expect("write pane")
            .redraw_scrollbar();
    }
    1 as ::core::ffi::c_int
}
fn screen_write_collect_flush_line(
    ctx: &mut screen_write_ctx,
    mut y: u_int,
    r: &mut Vec<visible_range>,
) -> u_int {
    if ctx.with_screen(|s| s.write_rows()[y as usize].items.is_empty()) {
        return 0 as u_int;
    }
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let wp = write_pane;
    let mut last: u_int = UINT_MAX;
    let mut items: u_int = 0 as u_int;
    let mut wsx: u_int = 0;
    let mut wsy: u_int = 0;
    let mut w_length: u_int = 0;
    let mut i: u_int = 0;
    let mut w_start: ::core::ffi::c_int = 0;
    let mut w_end: ::core::ffi::c_int = 0;
    let mut xoff: ::core::ffi::c_int = 0;
    let mut yoff: ::core::ffi::c_int = 0;
    let mut written: ::core::ffi::c_int = 0;
    let mut r_start: ::core::ffi::c_int = 0;
    let mut r_end: ::core::ffi::c_int = 0;
    let mut c_start: ::core::ffi::c_int = 0;
    let mut c_end: ::core::ffi::c_int = 0;
    if let Some(wp_value) = wp {
        wsx = wp_value.window_size().0;
        wsy = wp_value.window_size().1;
        xoff = wp_value.geometry().2;
        yoff = wp_value.geometry().3;
    } else {
        wsx = ctx.with_screen(|s| s.grid().sx);
        wsy = ctx.with_screen(|s| s.grid().sy);
        xoff = 0 as ::core::ffi::c_int;
        yoff = 0 as ::core::ffi::c_int;
    }
    if y.wrapping_add(yoff as u_int) >= wsy {
        return 0 as u_int;
    }
    WindowPane::visible_ranges(
        wp,
        0 as ::core::ffi::c_int,
        y.wrapping_add(yoff as u_int) as ::core::ffi::c_int,
        wsx,
        r,
    );
    let mut index = 0;
    // Copy each item out: drawing it moves the cursor through `ctx`.
    while let Some((ci_x, ci_used, ci_type, ci_bg, ci_wrapped, ci_gc)) = ctx.with_screen(|s| {
        s.write_rows()[y as usize]
            .items
            .get(index)
            .map(|ci| (ci.x, ci.used, ci.type_0, ci.bg, ci.wrapped, ci.gc))
    }) {
        log_debug(format_args!(
            "collect list: x={} (last {}), y={}, used={}",
            { ci_x },
            (last) as u32,
            { y },
            { ci_used }
        ));
        if last != UINT_MAX && ci_x <= last {
            fatalx(|out| {
                write!(
                    out,
                    "collect list bad order: {} <= {}",
                    { ci_x },
                    (last) as u32
                )
            });
        }
        w_length = 0 as u_int;
        written = 0 as ::core::ffi::c_int;
        i = 0 as u_int;
        while (i as usize) < r.len() {
            let ri = &r[i as usize];
            if !(ri.nx == 0 as u_int) {
                r_start = ri.px as ::core::ffi::c_int;
                r_end = ri.px.wrapping_add(ri.nx) as ::core::ffi::c_int;
                c_start = ci_x as ::core::ffi::c_int;
                c_end = ci_x.wrapping_add(ci_used) as ::core::ffi::c_int;
                if !(c_start + xoff >= r_end || c_end + xoff <= r_start) {
                    if r_start > c_start + xoff {
                        w_start = r_start - xoff;
                    } else {
                        w_start = c_start;
                    }
                    if c_end + xoff > r_end {
                        w_end = r_end - xoff;
                    } else {
                        w_end = c_end;
                    }
                    if !(w_end <= w_start) {
                        w_length = (w_end - w_start) as u_int;
                        if !(w_length <= 0 as u_int) {
                            screen_write_set_cursor(ctx, w_start, y as ::core::ffi::c_int);
                            let mut ttyctx = tty_ctx::default();
                            if ci_type as ::core::ffi::c_uint
                                == CLEAR as ::core::ffi::c_int as ::core::ffi::c_uint
                            {
                                screen_write_initctx(
                                    ctx,
                                    &mut ttyctx,
                                    1 as ::core::ffi::c_int,
                                    0 as ::core::ffi::c_int,
                                );
                                ttyctx.bg = ci_bg;
                                ttyctx.data = tty_command_data::Count(w_length);
                                tty_write(TtyCmd::ClearCharacter, &mut ttyctx);
                            } else {
                                screen_write_initctx(
                                    ctx,
                                    &mut ttyctx,
                                    0 as ::core::ffi::c_int,
                                    0 as ::core::ffi::c_int,
                                );
                                if ci_wrapped != 0 {
                                    ttyctx.flags |= TTY_CTX_WRAPPED;
                                }
                                let bytes = ctx.with_screen(|s| {
                                    s.write_rows()[y as usize].data
                                        [w_start as usize..w_start as usize + w_length as usize]
                                        .to_vec()
                                });
                                ttyctx.data = tty_command_data::Bytes(&bytes);
                                tty_write(TtyCmd::Cells(ctx, &ci_gc), &mut ttyctx);
                            }
                            items = items.wrapping_add(1);
                            written = 1 as ::core::ffi::c_int;
                        }
                    }
                }
            }
            i = i.wrapping_add(1);
        }
        if written != 0 {
            last = ci_x;
            ctx.with_screen_mut(|s| {
                s.write_rows_mut()[y as usize]
                    .items
                    .remove(index)
                    .expect("linked write command");
            });
        } else {
            index += 1;
        }
    }
    items
}
fn screen_write_collect_flush(
    ctx: &mut screen_write_ctx,
    scroll_only: ::core::ffi::c_int,
    from: &str,
) {
    screen_write_collect_flush_with_ranges(ctx, scroll_only, from, &mut Vec::new());
}

fn screen_write_collect_flush_with_ranges(
    ctx: &mut screen_write_ctx,
    scroll_only: ::core::ffi::c_int,
    from: &str,
    r: &mut Vec<visible_range>,
) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut current_block: u64;
    let wp = write_pane;
    let mut y: u_int = 0;
    let mut cx: u_int = 0;
    let mut cy: u_int = 0;
    let mut items: u_int = 0 as u_int;
    if !(wp.is_some() && wp.expect("write pane").output_suppressed()) {
        if ctx.with_screen(|s| s.mode) & MODE_SYNC != 0 {
            if ctx.scrolled != 0 as u_int {
                screen_write_should_draw_lines(
                    ctx,
                    ctx.with_screen(|s| s.rupper),
                    ctx.with_screen(|s| s.rlower.wrapping_add(1 as u_int).wrapping_sub(s.rupper)),
                );
            }
            y = 0 as u_int;
            while y < ctx.with_screen(|s| s.grid().sy) {
                if ctx.with_screen(|s| !s.write_rows()[y as usize].items.is_empty()) {
                    screen_write_should_draw_line(ctx, y);
                }
                y = y.wrapping_add(1);
            }
        } else {
            if ctx.scrolled != 0 as u_int {
                if screen_write_collect_flush_scrolled(ctx) == 0 {
                    current_block = 9123463459983562265;
                } else {
                    ctx.scrolled = 0 as u_int;
                    current_block = 8236137900636309791;
                }
            } else {
                current_block = 8236137900636309791;
            }
            match current_block {
                9123463459983562265 => {}
                _ => {
                    ctx.bg = 8 as u_int;
                    if scroll_only != 0 {
                        return;
                    }
                    cx = ctx.with_screen(|s| s.cx);
                    cy = ctx.with_screen(|s| s.cy);
                    y = 0 as u_int;
                    while y < ctx.with_screen(|s| s.grid().sy) {
                        items = items.wrapping_add(screen_write_collect_flush_line(ctx, y, r));
                        y = y.wrapping_add(1);
                    }
                    ctx.with_screen_mut(|s| s.cx = cx);
                    ctx.with_screen_mut(|s| s.cy = cy);
                    log_debug(format_args!(
                        "{}: flushed {} items ({})",
                        "screen_write_collect_flush",
                        (items) as u32,
                        from
                    ));
                    return;
                }
            }
        }
    }
    y = 0 as u_int;
    while y < ctx.with_screen(|s| s.grid().sy) {
        ctx.with_screen_mut(|s| s.write_rows_mut()[y as usize].items.clear());
        y = y.wrapping_add(1);
    }
    ctx.scrolled = 0 as u_int;
    ctx.bg = 8 as u_int;
}
fn screen_write_collect_insert(ctx: &mut screen_write_ctx) {
    let mut item = ctx.item.take().expect("active screen write context");
    ctx.with_screen_mut(|s| {
        let row = s.cy as usize;
        let items = &mut s.write_rows_mut()[row].items;
        let (before, wrapped) = screen_write_collect_trim(items, item.x, item.used);
        if wrapped {
            item.wrapped = 1;
        }
        items.insert(before, item);
    });
    ctx.item = Some(Box::default());
}
fn screen_write_collect_insert_clear(
    ctx: &mut screen_write_ctx,
    mut px: u_int,
    mut nx: u_int,
    mut bg: u_int,
) {
    let ci = screen_write_current_item(&mut ctx.item);
    if nx != 0 as u_int {
        ci.x = px;
        ci.used = nx;
        ci.type_0 = CLEAR;
        ci.bg = bg;
        screen_write_collect_insert(ctx);
    }
}
fn screen_write_clear_cell(gd: &mut grid, px: u_int, py: u_int) {
    let mut gc = grid_default_cell;
    grid_view_get_cell(gd, px, py, &mut gc);
    let bg = gc.bg;
    gc = grid_default_cell;
    gc.bg = bg;
    grid_view_set_cell(gd, px, py, &gc);
}
fn screen_write_insert_clears(ctx: &mut screen_write_ctx, mut px: u_int, mut nx: u_int) {
    let mut gc: grid_cell = grid_cell {
        data: utf8_data {
            data: [0; 32],
            have: 0,
            size: 0,
            width: 0,
        },
        attr: 0,
        flags: 0,
        fg: 0,
        bg: 0,
        us: 0,
        link: 0,
    };
    let mut xx: u_int = 0;
    let mut start: u_int = px;
    let mut n: u_int = 0;
    let mut bg: ::core::ffi::c_int = 8 as ::core::ffi::c_int;
    xx = px;
    while xx < px.wrapping_add(nx) {
        ctx.with_screen(|s| grid_view_get_cell(s.grid(), xx, s.cy, &mut gc));
        if xx == start {
            bg = gc.bg;
        } else if gc.bg != bg {
            n = xx.wrapping_sub(start);
            log_debug(format_args!(
                "{}: from {}, size {}",
                "screen_write_insert_clears",
                (start) as u32,
                (n) as u32
            ));
            screen_write_collect_insert_clear(ctx, start, n, bg as u_int);
            start = xx;
            bg = gc.bg;
        }
        xx = xx.wrapping_add(1);
    }
    log_debug(format_args!(
        "{}: from {}, size {}",
        "screen_write_insert_clears",
        (start) as u32,
        (xx.wrapping_sub(start)) as u32
    ));
    screen_write_collect_insert_clear(ctx, start, xx.wrapping_sub(start), bg as u_int);
}
pub fn screen_write_collect_end(ctx: &mut screen_write_ctx) {
    let (used, collected_cell) = {
        let item = screen_write_current_item(&mut ctx.item);
        if item.used == 0 {
            return;
        }
        (item.used, item.gc)
    };
    let (cx, row) = ctx.with_screen(|s| (s.cx, s.cy as usize));
    let start = {
        let item = screen_write_current_item(&mut ctx.item);
        item.x = cx;
        item.x
    };
    let mut gc: grid_cell = grid_cell {
        data: utf8_data {
            data: [0; 32],
            have: 0,
            size: 0,
            width: 0,
        },
        attr: 0,
        flags: 0,
        fg: 0,
        bg: 0,
        us: 0,
        link: 0,
    };
    let mut xx: u_int = 0;
    let mut bx: u_int = 0 as u_int;
    let mut bnx: u_int = 0 as u_int;
    screen_write_collect_insert(ctx);
    ctx.with_screen(|s| {
        log_debug(format_args!(
            "{}: {} {} (at {},{})",
            "screen_write_collect_end",
            { used },
            log_bytes(&s.write_rows()[row].data[start as usize..start as usize + used as usize]),
            { s.cx },
            { s.cy }
        ))
    });
    if ctx.with_screen(|s| s.cx) != 0 as u_int {
        xx = ctx.with_screen(|s| s.cx);
        while xx > 0 as u_int {
            ctx.with_screen(|s| grid_view_get_cell(s.grid(), xx, s.cy, &mut gc));
            if !(gc.flags as ::core::ffi::c_int) & GRID_FLAG_PADDING != 0 {
                break;
            }
            let screen_cy = ctx.with_screen(|s| s.cy);
            ctx.with_screen_mut(|s| screen_write_clear_cell(s.grid_mut(), xx, screen_cy));
            log_debug(format_args!(
                "{}: padding erased (before) at {} (cx {})",
                "screen_write_collect_end",
                (xx) as u32,
                { ctx.with_screen(|s| s.cx) }
            ));
            xx = xx.wrapping_sub(1);
        }
        if xx != ctx.with_screen(|s| s.cx) {
            if xx == 0 as u_int {
                ctx.with_screen(|s| grid_view_get_cell(s.grid(), 0 as u_int, s.cy, &mut gc));
            }
            if gc.data.width as ::core::ffi::c_int > 1 as ::core::ffi::c_int
                || gc.flags as ::core::ffi::c_int & GRID_FLAG_PADDING != 0
            {
                let screen_cy = ctx.with_screen(|s| s.cy);
                ctx.with_screen_mut(|s| screen_write_clear_cell(s.grid_mut(), xx, screen_cy));
                log_debug(format_args!(
                    "{}: padding erased (before) at {} (cx {})",
                    "screen_write_collect_end",
                    (xx) as u32,
                    { ctx.with_screen(|s| s.cx) }
                ));
            }
            bx = xx;
            bnx = ctx.with_screen(|s| s.cx.wrapping_sub(xx));
        }
    }
    let (cx, cy) = (ctx.with_screen(|s| s.cx), ctx.with_screen(|s| s.cy));
    ctx.with_screen_mut(|screen| {
        // Borrow the collected bytes and the grid as disjoint fields.
        let cl = &screen
            .write_list
            .as_deref()
            .expect("screen write rows are initialized")[row];
        let bytes = &cl.data[start as usize..start as usize + used as usize];
        grid_view_set_cells(
            screen.grid.as_deref_mut().expect("screen is initialized"),
            cx,
            cy,
            &collected_cell,
            bytes,
        );
    });
    if bnx != 0 as u_int {
        screen_write_insert_clears(ctx, bx, bnx);
    }
    screen_write_set_cursor(
        ctx,
        ctx.with_screen(|s| s.cx.wrapping_add(used)) as ::core::ffi::c_int,
        -(1 as ::core::ffi::c_int),
    );
    xx = ctx.with_screen(|s| s.cx);
    while xx < ctx.with_screen(|s| s.grid().sx) {
        ctx.with_screen(|s| grid_view_get_cell(s.grid(), xx, s.cy, &mut gc));
        if !(gc.flags as ::core::ffi::c_int) & GRID_FLAG_PADDING != 0 {
            break;
        }
        let screen_cy = ctx.with_screen(|s| s.cy);
        ctx.with_screen_mut(|s| screen_write_clear_cell(s.grid_mut(), xx, screen_cy));
        log_debug(format_args!(
            "{}: padding erased (after) at {} (cx {})",
            "screen_write_collect_end",
            (xx) as u32,
            { ctx.with_screen(|s| s.cx) }
        ));
        xx = xx.wrapping_add(1);
    }
    if xx != ctx.with_screen(|s| s.cx) {
        screen_write_insert_clears(
            ctx,
            ctx.with_screen(|s| s.cx),
            xx.wrapping_sub(ctx.with_screen(|s| s.cx)),
        );
    }
}
pub fn screen_write_collect_add(ctx: &mut screen_write_ctx, gc: &grid_cell) {
    let (mode, selected) = ctx.with_screen(|s| (s.mode, s.sel.is_some()));
    if gc.data.width as ::core::ffi::c_int != 1 as ::core::ffi::c_int
        || gc.data.size as ::core::ffi::c_int != 1 as ::core::ffi::c_int
        || gc.data.data[0] as ::core::ffi::c_int >= 0x7f as ::core::ffi::c_int
        || (gc.flags as ::core::ffi::c_int & GRID_FLAG_TAB != 0)
        || (gc.attr as ::core::ffi::c_int & GRID_ATTR_CHARSET != 0)
        || (!mode & MODE_WRAP != 0)
        || (mode & MODE_INSERT != 0)
        || selected
    {
        screen_write_collect_end(ctx);
        screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_collect_add");
        screen_write_cell(ctx, gc);
        return;
    }
    screen_write_collect_bytes(ctx, gc, &[gc.data.data[0]]);
}
/// Add printable ASCII `bytes` in `gc`'s style, as one
/// [`screen_write_collect_add`] per byte would.
pub fn screen_write_collect_add_run(ctx: &mut screen_write_ctx, gc: &grid_cell, bytes: &[u8]) {
    let Some(&first) = bytes.first() else {
        return;
    };
    let mut cell = *gc;
    utf8_set(&mut cell.data, first);
    let (mode, selected) = ctx.with_screen(|s| (s.mode, s.sel.is_some()));
    if (gc.flags as ::core::ffi::c_int & GRID_FLAG_TAB != 0)
        || (gc.attr as ::core::ffi::c_int & GRID_ATTR_CHARSET != 0)
        || (!mode & MODE_WRAP != 0)
        || (mode & MODE_INSERT != 0)
        || selected
    {
        for &byte in bytes {
            utf8_set(&mut cell.data, byte);
            screen_write_collect_add(ctx, &cell);
        }
        return;
    }
    screen_write_collect_bytes(ctx, &cell, bytes);
}
fn screen_write_collect_bytes(ctx: &mut screen_write_ctx, gc: &grid_cell, mut bytes: &[u8]) {
    let sx = ctx.with_screen(|s| s.grid().sx);
    while let Some(&first) = bytes.first() {
        let mut cx = ctx.with_screen(|s| s.cx);
        if cx > sx.wrapping_sub(1 as u_int)
            || screen_write_current_item(&mut ctx.item).used
                > sx.wrapping_sub(1 as u_int).wrapping_sub(cx)
        {
            screen_write_collect_end(ctx);
            cx = ctx.with_screen(|s| s.cx);
        }
        if cx > sx.wrapping_sub(1 as u_int) {
            log_debug(format_args!(
                "{}: wrapped at {},{}",
                "screen_write_collect_add",
                { ctx.with_screen(|s| s.cx) },
                { ctx.with_screen(|s| s.cy) }
            ));
            screen_write_current_item(&mut ctx.item).wrapped = 1 as ::core::ffi::c_int;
            screen_write_linefeed(ctx, 1 as ::core::ffi::c_int, 8 as u_int);
            screen_write_set_cursor(ctx, 0 as ::core::ffi::c_int, -(1 as ::core::ffi::c_int));
        }
        let used = {
            let ci = screen_write_current_item(&mut ctx.item);
            if ci.used == 0 {
                ci.gc = *gc;
                ci.gc.data.data[0] = first;
            }
            ci.used
        };
        let count = ctx.with_screen_mut(|s| {
            let (width, cx, cy) = (s.grid().sx as usize, s.cx, s.cy);
            let row = &mut s.write_rows_mut()[cy as usize];
            if row.data.is_empty() {
                if width == 0 {
                    fatalx(|out| out.write_all(b"xmalloc: zero size"));
                }
                row.data.resize_with(width, || 0);
            }
            let at = cx.wrapping_add(used) as usize;
            let count = bytes.len().min(width - at);
            row.data[at..at + count].copy_from_slice(&bytes[..count]);
            count
        });
        let ci = screen_write_current_item(&mut ctx.item);
        ci.used = ci.used.wrapping_add(count as u_int);
        bytes = &bytes[count..];
    }
}
pub fn screen_write_cell(ctx: &mut screen_write_ctx, gc: &grid_cell) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut r = Vec::new();
    let wp = write_pane;
    let ud = &gc.data;
    let mut tmp_gc: grid_cell = grid_cell {
        data: utf8_data {
            data: [0; 32],
            have: 0,
            size: 0,
            width: 0,
        },
        attr: 0,
        flags: 0,
        fg: 0,
        bg: 0,
        us: 0,
        link: 0,
    };
    let mut now_gc: grid_cell = grid_cell {
        data: utf8_data {
            data: [0; 32],
            have: 0,
            size: 0,
            width: 0,
        },
        attr: 0,
        flags: 0,
        fg: 0,
        bg: 0,
        us: 0,
        link: 0,
    };
    let mut ttyctx = tty_ctx::default();
    let mut sx: u_int = ctx.with_screen(|s| s.grid().sx);
    let mut sy: u_int = ctx.with_screen(|s| s.grid().sy);
    let mut width: u_int = ud.width as u_int;
    let mut xx: u_int = 0;
    let mut not_wrap: u_int = 0;
    let mut i: u_int = 0;
    let mut n: u_int = 0;
    let mut vis: u_int = 0;
    let mut selected: ::core::ffi::c_int = 0;
    let mut skip: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
    let mut redraw: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    let mut yoff: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    let mut xoff: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    if gc.flags as ::core::ffi::c_int & GRID_FLAG_PADDING != 0 {
        return;
    }
    if screen_write_combine(ctx, gc) != 0 as ::core::ffi::c_int {
        return;
    }
    screen_write_collect_flush(ctx, 1 as ::core::ffi::c_int, "screen_write_cell");
    if !ctx.with_screen(|s| s.mode) & MODE_WRAP != 0
        && width > 1 as u_int
        && (width > sx
            || ctx.with_screen(|s| s.cx) != sx
                && ctx.with_screen(|s| s.cx) > sx.wrapping_sub(width))
    {
        return;
    }
    if ctx.with_screen(|s| s.mode) & MODE_INSERT != 0 {
        let (screen_cx, screen_cy) = (ctx.with_screen(|s| s.cx), ctx.with_screen(|s| s.cy));
        ctx.with_screen_mut(|s| {
            grid_view_insert_cells(s.grid_mut(), screen_cx, screen_cy, width, 8 as u_int)
        });
        skip = 0 as ::core::ffi::c_int;
    }
    if ctx.with_screen(|s| s.mode) & MODE_WRAP != 0
        && ctx.with_screen(|s| s.cx) > sx.wrapping_sub(width)
    {
        log_debug(format_args!(
            "{}: wrapped at {},{}",
            "screen_write_cell",
            { ctx.with_screen(|s| s.cx) },
            { ctx.with_screen(|s| s.cy) }
        ));
        screen_write_linefeed(ctx, 1 as ::core::ffi::c_int, 8 as u_int);
        screen_write_set_cursor(ctx, 0 as ::core::ffi::c_int, -(1 as ::core::ffi::c_int));
        screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_cell");
    }
    if ctx.with_screen(|s| s.cx) > sx.wrapping_sub(width)
        || ctx.with_screen(|s| s.cy) > sy.wrapping_sub(1 as u_int)
    {
        return;
    }
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        0 as ::core::ffi::c_int,
        0 as ::core::ffi::c_int,
    );
    let extended = ctx.with_screen(|s| {
        grid_get_line(s.grid(), s.grid().hsize.wrapping_add(s.cy)).flags as ::core::ffi::c_int
            & GRID_LINE_EXTENDED
            != 0
    });
    if extended {
        ctx.with_screen(|s| grid_view_get_cell(s.grid(), s.cx, s.cy, &mut now_gc));
        let (cx, cy) = (ctx.with_screen(|s| s.cx), ctx.with_screen(|s| s.cy));
        if ctx.with_screen_mut(|s| screen_write_overwrite(s.grid_mut(), cx, cy, &now_gc, width))
            != 0
        {
            redraw = 1 as ::core::ffi::c_int;
            skip = 0 as ::core::ffi::c_int;
        }
    }
    xx = ctx.with_screen(|s| s.cx.wrapping_add(1 as u_int));
    while xx < ctx.with_screen(|s| s.cx.wrapping_add(width)) {
        log_debug(format_args!(
            "{}: new padding at {},{}",
            "screen_write_cell",
            (xx) as u32,
            { ctx.with_screen(|s| s.cy) }
        ));
        let screen_cy = ctx.with_screen(|s| s.cy);
        ctx.with_screen_mut(|s| grid_view_set_padding(s.grid_mut(), xx, screen_cy, gc.bg));
        skip = 0 as ::core::ffi::c_int;
        xx = xx.wrapping_add(1);
    }
    if skip != 0 {
        skip = ctx.with_screen(|s| {
            let gl = grid_get_line(s.grid(), s.grid().hsize.wrapping_add(s.cy));
            if s.cx >= gl.cellsize as u_int {
                return grid_cells_equal(gc, &grid_default_cell) as ::core::ffi::c_int;
            }
            let gce = &gl.celldata[s.cx as usize];
            if gce.flags as ::core::ffi::c_int & GRID_FLAG_EXTENDED != 0
                || (gc.flags as ::core::ffi::c_int != gce.flags as ::core::ffi::c_int)
                || (gc.attr as ::core::ffi::c_int
                    != gce.c2rust_unnamed.data().attr as ::core::ffi::c_int)
                || (gc.fg != gce.c2rust_unnamed.data().fg as ::core::ffi::c_int)
                || (gc.bg != gce.c2rust_unnamed.data().bg as ::core::ffi::c_int)
                || (gc.data.width as ::core::ffi::c_int != 1 as ::core::ffi::c_int)
                || (gc.data.size as ::core::ffi::c_int != 1 as ::core::ffi::c_int)
                || (gce.c2rust_unnamed.data().data as ::core::ffi::c_int
                    != gc.data.data[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_int)
            {
                return 0;
            }
            skip
        });
    }
    ctx.with_screen(|s| selected = screen_check_selection(&*s, s.cx, s.cy));
    if selected != 0 && !(gc.flags as ::core::ffi::c_int) & GRID_FLAG_SELECTED != 0 {
        tmp_gc = *gc;
        tmp_gc.flags = (tmp_gc.flags as ::core::ffi::c_int | GRID_FLAG_SELECTED) as u_char;
        let (screen_cx, screen_cy) = (ctx.with_screen(|s| s.cx), ctx.with_screen(|s| s.cy));
        ctx.with_screen_mut(|s| grid_view_set_cell(s.grid_mut(), screen_cx, screen_cy, &tmp_gc));
    } else if selected == 0 && gc.flags as ::core::ffi::c_int & GRID_FLAG_SELECTED != 0 {
        tmp_gc = *gc;
        tmp_gc.flags = (tmp_gc.flags as ::core::ffi::c_int & !GRID_FLAG_SELECTED) as u_char;
        let (screen_cx, screen_cy) = (ctx.with_screen(|s| s.cx), ctx.with_screen(|s| s.cy));
        ctx.with_screen_mut(|s| grid_view_set_cell(s.grid_mut(), screen_cx, screen_cy, &tmp_gc));
    } else if skip == 0 {
        let (screen_cx, screen_cy) = (ctx.with_screen(|s| s.cx), ctx.with_screen(|s| s.cy));
        ctx.with_screen_mut(|s| grid_view_set_cell(s.grid_mut(), screen_cx, screen_cy, gc));
    }
    if selected != 0 {
        skip = 0 as ::core::ffi::c_int;
    }
    if let Some(wp_value) = wp {
        xoff = wp_value.geometry().2;
        yoff = wp_value.geometry().3;
    }
    WindowPane::visible_ranges(
        wp,
        (xoff as u_int).wrapping_add(ctx.with_screen(|s| s.cx)) as ::core::ffi::c_int,
        ctx.with_screen(|s| s.cy.wrapping_add(yoff as u_int)) as ::core::ffi::c_int,
        width,
        &mut r,
    );
    not_wrap = (ctx.with_screen(|s| s.mode) & MODE_WRAP == 0) as ::core::ffi::c_int as u_int;
    if ctx.with_screen(|s| s.cx) <= sx.wrapping_sub(not_wrap).wrapping_sub(width) {
        screen_write_set_cursor(
            ctx,
            ctx.with_screen(|s| s.cx.wrapping_add(width)) as ::core::ffi::c_int,
            -(1 as ::core::ffi::c_int),
        );
    } else {
        screen_write_set_cursor(
            ctx,
            sx.wrapping_sub(not_wrap) as ::core::ffi::c_int,
            -(1 as ::core::ffi::c_int),
        );
    }
    if ctx.with_screen(|s| s.mode) & MODE_INSERT != 0 {
        screen_write_collect_flush_with_ranges(ctx, 0, "screen_write_cell", &mut r);
        ttyctx.data = tty_command_data::Count(width);
        if screen_write_should_draw_line(ctx, ctx.with_screen(|s| s.cy)) != 0 {
            tty_write(TtyCmd::InsertCharacter(ctx), &mut ttyctx);
        }
    }
    if skip != 0 || screen_write_should_draw_line(ctx, ctx.with_screen(|s| s.cy)) == 0 {
        return;
    }
    if redraw != 0 && wp.is_some() {
        screen_write_redraw_line(ctx, &mut ttyctx, ctx.with_screen(|s| s.cy), &mut r);
        return;
    }
    if selected != 0 {
        if let Some(selected) = ctx.with_screen(|s| screen_select_cell(s, gc)) {
            tmp_gc = selected;
        }
    } else {
        tmp_gc = *gc;
    }
    i = 0 as u_int;
    vis = 0 as u_int;
    while (i as usize) < r.len() {
        vis = vis.wrapping_add(r[i as usize].nx);
        i = i.wrapping_add(1);
    }
    if vis >= width {
        if screen_write_should_draw_line(ctx, ctx.with_screen(|s| s.cy)) != 0 {
            tty_write(TtyCmd::Cell(ctx, &tmp_gc), &mut ttyctx);
        }
        return;
    }
    utf8_set(&mut tmp_gc.data, ' ' as i32 as u_char);
    if screen_write_should_draw_line(ctx, ctx.with_screen(|s| s.cy)) == 0 {
        return;
    }
    i = 0 as u_int;
    while (i as usize) < r.len() {
        let ri = &r[i as usize];
        if !(ri.nx == 0 as u_int) {
            n = 0 as u_int;
            while n < ri.nx {
                ttyctx.ocx =
                    (ri.px as ::core::ffi::c_int - xoff + n as ::core::ffi::c_int) as u_int;
                tty_write(TtyCmd::Cell(ctx, &tmp_gc), &mut ttyctx);
                n = n.wrapping_add(1);
            }
        }
        i = i.wrapping_add(1);
    }
}
fn screen_write_combine(ctx: &mut screen_write_ctx, gc: &grid_cell) -> ::core::ffi::c_int {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut r = Vec::new();
    let wp = write_pane;
    let ud = &gc.data;
    let mut i: u_int = 0;
    let mut n: u_int = 0;
    let mut cx: u_int = ctx.with_screen(|s| s.cx);
    let mut cy: u_int = ctx.with_screen(|s| s.cy);
    let mut vis: u_int = 0;
    let mut last: grid_cell = grid_cell {
        data: utf8_data {
            data: [0; 32],
            have: 0,
            size: 0,
            width: 0,
        },
        attr: 0,
        flags: 0,
        fg: 0,
        bg: 0,
        us: 0,
        link: 0,
    };
    let mut ttyctx = tty_ctx::default();
    let mut force_wide: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    let mut zero_width: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    let mut xoff: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    let mut yoff: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    if utf8_is_hangul_filler(ud) != 0 {
        return 1 as ::core::ffi::c_int;
    }
    if utf8_is_zwj(ud) != 0 {
        zero_width = 1 as ::core::ffi::c_int;
    } else if utf8_is_vs(ud) != 0 {
        zero_width = 1 as ::core::ffi::c_int;
        if OptionsScope::GlobalServer
            .with_local(|oo| options_get_number(oo, c"variation-selector-always-wide"))
            != 0
        {
            force_wide = 1 as ::core::ffi::c_int;
        }
    } else if ud.width as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        zero_width = 1 as ::core::ffi::c_int;
    }
    if (ud.size as ::core::ffi::c_int) < 2 as ::core::ffi::c_int || cx == 0 as u_int {
        return zero_width;
    }
    log_debug(format_args!(
        "{}: character {} at {},{} (width {})",
        "screen_write_combine",
        log_bytes(&ud.data[..ud.size as usize]),
        (cx) as u32,
        (cy) as u32,
        (ud.width as ::core::ffi::c_int) as u32
    ));
    n = 1 as u_int;
    ctx.with_screen(|s| grid_view_get_cell(s.grid(), cx.wrapping_sub(n), cy, &mut last));
    if cx != 1 as u_int && last.flags as ::core::ffi::c_int & GRID_FLAG_PADDING != 0 {
        n = 2 as u_int;
        ctx.with_screen(|s| grid_view_get_cell(s.grid(), cx.wrapping_sub(n), cy, &mut last));
    }
    if n != last.data.width as u_int || last.flags as ::core::ffi::c_int & GRID_FLAG_PADDING != 0 {
        return zero_width;
    }
    if zero_width == 0 {
        match hanguljamo_check_state(&last.data, ud) as ::core::ffi::c_uint {
            3 => return 1 as ::core::ffi::c_int,
            1 => return 0 as ::core::ffi::c_int,
            0 => {
                if utf8_should_combine(&last.data, ud) != 0
                    || (utf8_should_combine(ud, &last.data) != 0)
                {
                    force_wide = 1 as ::core::ffi::c_int;
                } else if utf8_has_zwj(&last.data) == 0 {
                    return 0 as ::core::ffi::c_int;
                }
            }
            _ => {}
        }
    }
    if (last.data.size as ::core::ffi::c_int + ud.size as ::core::ffi::c_int) as usize
        > ::core::mem::size_of::<[u_char; 32]>() as usize
    {
        return zero_width;
    }
    screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_combine");
    log_debug(format_args!(
        "{}: {} -> {} at {},{} (offset {}, width {})",
        "screen_write_combine",
        log_bytes(&ud.data[..ud.size as usize]),
        log_bytes(&last.data.data[..last.data.size as usize]),
        (cx.wrapping_sub(n)) as u32,
        (cy) as u32,
        (n) as u32,
        (last.data.width as ::core::ffi::c_int) as u32
    ));
    let size = last.data.size as usize;
    let combined_size = size + ud.size as usize;
    last.data.data[size..combined_size].copy_from_slice(&ud.data[..ud.size as usize]);
    last.data.size = combined_size as u_char;
    if last.data.width as ::core::ffi::c_int == 1 as ::core::ffi::c_int && force_wide != 0 {
        last.data.width = 2 as u_char;
        n = 2 as u_int;
        cx = cx.wrapping_add(1);
    } else {
        force_wide = 0 as ::core::ffi::c_int;
    }
    ctx.with_screen_mut(|s| grid_view_set_cell(s.grid_mut(), cx.wrapping_sub(n), cy, &last));
    if force_wide != 0 {
        ctx.with_screen_mut(|s| {
            grid_view_set_padding(s.grid_mut(), cx.wrapping_sub(1 as u_int), cy, last.bg)
        });
    }
    if let Some(wp_value) = wp {
        xoff = wp_value.geometry().2;
        yoff = wp_value.geometry().3;
    }
    WindowPane::visible_ranges(
        wp,
        (xoff as u_int).wrapping_add(cx).wrapping_sub(n) as ::core::ffi::c_int,
        cy.wrapping_add(yoff as u_int) as ::core::ffi::c_int,
        n,
        &mut r,
    );
    i = 0 as u_int;
    vis = 0 as u_int;
    while (i as usize) < r.len() {
        vis = vis.wrapping_add(r[i as usize].nx);
        i = i.wrapping_add(1);
    }
    if vis < n {
        return 1 as ::core::ffi::c_int;
    }
    screen_write_set_cursor(
        ctx,
        cx.wrapping_sub(n) as ::core::ffi::c_int,
        cy as ::core::ffi::c_int,
    );
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        0 as ::core::ffi::c_int,
        0 as ::core::ffi::c_int,
    );
    if force_wide != 0 {
        ttyctx.flags |= TTY_CTX_CELL_INVALIDATE;
    }
    if screen_write_should_draw_line(ctx, cy) != 0 {
        tty_write(TtyCmd::Cell(ctx, &last), &mut ttyctx);
    }
    screen_write_set_cursor(ctx, cx as ::core::ffi::c_int, cy as ::core::ffi::c_int);
    1 as ::core::ffi::c_int
}
fn screen_write_overwrite(
    gd: &mut grid,
    cx: u_int,
    cy: u_int,
    gc: &grid_cell,
    mut width: u_int,
) -> ::core::ffi::c_int {
    let mut tmp_gc: grid_cell = grid_cell {
        data: utf8_data {
            data: [0; 32],
            have: 0,
            size: 0,
            width: 0,
        },
        attr: 0,
        flags: 0,
        fg: 0,
        bg: 0,
        us: 0,
        link: 0,
    };
    let mut xx: u_int = 0;
    let mut done: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    if gc.flags as ::core::ffi::c_int & GRID_FLAG_PADDING != 0 {
        xx = cx.wrapping_add(1 as u_int);
        loop {
            xx = xx.wrapping_sub(1);
            if !(xx > 0 as u_int) {
                break;
            }
            grid_view_get_cell(gd, xx, cy, &mut tmp_gc);
            if !(tmp_gc.flags as ::core::ffi::c_int) & GRID_FLAG_PADDING != 0 {
                break;
            }
            log_debug(format_args!(
                "{}: padding at {},{}",
                "screen_write_overwrite",
                (xx) as u32,
                { cy }
            ));
            screen_write_clear_cell(gd, xx, cy);
        }
        log_debug(format_args!(
            "{}: character at {},{}",
            "screen_write_overwrite",
            (xx) as u32,
            { cy }
        ));
        screen_write_clear_cell(gd, xx, cy);
        done = 1 as ::core::ffi::c_int;
    }
    if width != 1 as u_int
        || gc.data.width as ::core::ffi::c_int != 1 as ::core::ffi::c_int
        || gc.flags as ::core::ffi::c_int & GRID_FLAG_PADDING != 0
    {
        xx = cx.wrapping_add(width).wrapping_sub(1 as u_int);
        loop {
            xx = xx.wrapping_add(1);
            if !(xx < gd.sx) {
                break;
            }
            grid_view_get_cell(gd, xx, cy, &mut tmp_gc);
            if !(tmp_gc.flags as ::core::ffi::c_int) & GRID_FLAG_PADDING != 0 {
                break;
            }
            log_debug(format_args!(
                "{}: overwrite at {},{}",
                "screen_write_overwrite",
                (xx) as u32,
                { cy }
            ));
            screen_write_clear_cell(gd, xx, cy);
            done = 1 as ::core::ffi::c_int;
        }
    }
    done
}
pub fn screen_write_setselection(ctx: &mut screen_write_ctx, clip: &CStr, data: &[u8]) {
    let mut ttyctx = tty_ctx::default();
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        0 as ::core::ffi::c_int,
        0 as ::core::ffi::c_int,
    );
    ttyctx.data = tty_command_data::Selection { clip, data };
    tty_write(TtyCmd::SetSelection, &mut ttyctx);
}
pub fn screen_write_rawstring(
    ctx: &mut screen_write_ctx,
    data: &[u8],
    mut allow_invisible_panes: ::core::ffi::c_int,
) {
    let mut ttyctx = tty_ctx::default();
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        0 as ::core::ffi::c_int,
        0 as ::core::ffi::c_int,
    );
    if allow_invisible_panes != 0 {
        ttyctx.flags |= TTY_CTX_INVISIBLE_PANES;
    }
    ttyctx.data = tty_command_data::Bytes(data);
    tty_write(TtyCmd::RawString, &mut ttyctx);
}
pub fn screen_write_image(
    ctx: &mut screen_write_ctx,
    protocol: crate::tty::ImageProtocol,
    pos: Option<(u_int, u_int)>,
    data: &[u8],
) {
    screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_image");
    let mut ttyctx = tty_ctx::default();
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        0 as ::core::ffi::c_int,
        0 as ::core::ffi::c_int,
    );
    ttyctx.data = tty_command_data::Bytes(data);
    tty_write(TtyCmd::Image(protocol, pos), &mut ttyctx);
}
pub fn screen_write_alternateon(
    ctx: &mut screen_write_ctx,
    gc: &grid_cell,
    cursor: ::core::ffi::c_int,
) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut ttyctx = tty_ctx::default();
    let _wp = write_pane;
    if write_pane_owner
        .as_ref()
        .is_some_and(|pane| !pane.alternate_screen_allowed())
    {
        return;
    }
    screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_alternateon");
    if ctx.with_screen_mut(|s| screen_alternate_on(s, gc, cursor)) == 0 {
        return;
    }
    let kitty_ids = ctx.with_screen(screen::kitty_outer_ids);
    for outer_id in kitty_ids {
        let seq = format!("\x1B_Ga=d,d=I,i={outer_id},q=2\x1B\\");
        screen_write_image(
            ctx,
            crate::tty::ImageProtocol::Kitty,
            None,
            seq.as_bytes(),
        );
    }
    ctx.with_screen_mut(|s| {
        s.saved_sixel_images = std::mem::take(&mut s.sixel_images);
        s.saved_kitty_images = std::mem::take(&mut s.kitty_images);
        s.kitty_pending = None;
    });
    if let Some(pane) = write_pane_owner.as_ref() {
        pane.alternate_screen_changed(true);
    }
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        1 as ::core::ffi::c_int,
        0 as ::core::ffi::c_int,
    );
    if let Some(redraw_cb) = &ttyctx.redraw_cb {
        redraw_cb(&ttyctx);
    }
}
pub fn screen_write_alternateoff(
    ctx: &mut screen_write_ctx,
    gc: &mut grid_cell,
    cursor: ::core::ffi::c_int,
) {
    let write_pane_owner = ctx.wp.upgrade();
    let write_pane = write_pane_owner.as_ref();
    let mut ttyctx = tty_ctx::default();
    let _wp = write_pane;
    if write_pane_owner
        .as_ref()
        .is_some_and(|pane| !pane.alternate_screen_allowed())
    {
        return;
    }
    screen_write_collect_flush(ctx, 0 as ::core::ffi::c_int, "screen_write_alternateoff");
    if ctx.with_screen_mut(|s| screen_alternate_off(s, Some(gc), cursor)) == 0 {
        return;
    }
    let alt_kitty_ids = ctx.with_screen(screen::kitty_outer_ids);
    for outer_id in alt_kitty_ids {
        let seq = format!("\x1B_Ga=d,d=I,i={outer_id},q=2\x1B\\");
        screen_write_image(
            ctx,
            crate::tty::ImageProtocol::Kitty,
            None,
            seq.as_bytes(),
        );
    }
    let restored_kitty = ctx.with_screen_mut(|s| {
        s.sixel_images = std::mem::take(&mut s.saved_sixel_images);
        s.kitty_images = std::mem::take(&mut s.saved_kitty_images);
        s.kitty_pending = None;
        s.kitty_images.clone()
    });
    let (pane_sx, pane_sy) = ctx.with_screen(|s| (s.grid().sx, s.grid().sy));
    for img in &restored_kitty {
        let has_visible = img.placements.iter().any(|p| {
            p.x < pane_sx
                && p.y < pane_sy as i32
                && p.y.saturating_add(p.rows.max(1) as i32) > 0
        });
        if !has_visible {
            continue;
        }
        let stream = img.format_transmit_stream();
        screen_write_image(ctx, crate::tty::ImageProtocol::Kitty, None, &stream);
        for p in &img.placements {
            if p.x >= pane_sx
                || p.y >= pane_sy as i32
                || p.y.saturating_add(p.rows.max(1) as i32) <= 0
            {
                continue;
            }
            let clip_top = (-p.y).max(0) as u32;
            let emit_y = p.y.max(0) as u32;
            let visible_rows = p
                .rows
                .saturating_sub(clip_top)
                .min(pane_sy.saturating_sub(emit_y));
            let visible_cols = p.cols.min(pane_sx.saturating_sub(p.x));
            let seq = p.format_seq_clipped(
                img.outer_id,
                img.pixel_size,
                clip_top,
                visible_rows,
                visible_cols,
            );
            screen_write_image(
                ctx,
                crate::tty::ImageProtocol::Kitty,
                Some((p.x, emit_y)),
                &seq,
            );
        }
    }
    if let Some(pane) = write_pane_owner.as_ref() {
        pane.alternate_screen_changed(false);
    }
    screen_write_initctx(
        ctx,
        &mut ttyctx,
        1 as ::core::ffi::c_int,
        0 as ::core::ffi::c_int,
    );
    if let Some(redraw_cb) = &ttyctx.redraw_cb {
        redraw_cb(&ttyctx);
    }
}

#[cfg(test)]
mod write_ctx_tests {
    use super::{
        SCREEN_WRITE_SYNC, WindowPane, grid_cells_equal, grid_default_cell, screen,
        screen_write_collect_add, screen_write_initctx, screen_write_start,
        screen_write_start_callback, screen_write_stop, tty_ctx, window_pane,
    };
    use crate::shared::colour::colour_palette;
    use std::{cell::Cell, rc::Rc};

    struct DropCounter(Rc<Cell<usize>>);

    impl Drop for DropCounter {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn stopping_a_context_releases_its_callback() {
        let mut s = screen::empty();
        s.grid = Some(crate::grid::grid_create(8, 2, 0));
        let drops = Rc::new(Cell::new(0));
        for pass in 0..3 {
            let owner = DropCounter(drops.clone());
            let mut ctx = screen_write_start_callback(
                &mut s,
                Some(Box::new(move |_| {
                    let _ = &owner;
                })),
            );
            assert_eq!(drops.get(), pass);
            assert!(ctx.item.is_some());
            assert_eq!(ctx.bg, 8);
            screen_write_collect_add(&mut ctx, &grid_default_cell);
            screen_write_stop(ctx);
            assert_eq!(drops.get(), pass + 1);
        }
        let ctx = screen_write_start(&mut s);
        assert!(ctx.init_ctx_cb.is_none());
        screen_write_stop(ctx);
        assert_eq!(drops.get(), 3);
        assert_eq!(s.cx, 3);
    }

    #[test]
    fn callback_defaults_and_palette_fallback_share_the_owned_style_cell() {
        let mut s = screen::empty();
        s.grid = Some(crate::grid::grid_create(8, 2, 0));
        let pane = std::rc::Rc::new(std::cell::RefCell::new(window_pane::default()));
        *pane.borrow_palette_mut() = colour_palette { fg: 3, bg: 4, ..Default::default() };
        let palette_observer = std::rc::Rc::downgrade(&pane);
        let mut ctx = screen_write_start_callback(
            &mut s,
            Some(Box::new(move |ttyctx| {
                ttyctx.style_ctx.defaults.fg = 7;
                ttyctx.style_ctx.palette =
                    crate::shared::tty::PaletteSource::Pane(palette_observer.clone());
            })),
        );
        ctx.flags = SCREEN_WRITE_SYNC;
        let mut ttyctx = tty_ctx::default();
        screen_write_initctx(&mut ctx, &mut ttyctx, 0, 0);
        assert_eq!(
            (ttyctx.style_ctx.defaults.fg, ttyctx.style_ctx.defaults.bg),
            (7, 4)
        );
        let previous = std::hint::black_box(ttyctx);
        pane.borrow_palette_mut().bg = 6;
        ttyctx = tty_ctx::default();
        screen_write_initctx(&mut ctx, &mut ttyctx, 0, 0);
        assert_eq!(
            (ttyctx.style_ctx.defaults.fg, ttyctx.style_ctx.defaults.bg),
            (7, 6)
        );
        assert_eq!(
            (
                previous.style_ctx.defaults.fg,
                previous.style_ctx.defaults.bg
            ),
            (7, 4)
        );
        screen_write_stop(ctx);
    }

    #[test]
    fn resetting_a_terminal_context_drops_both_owned_callbacks() {
        let mut s = screen::empty();
        s.grid = Some(crate::grid::grid_create(8, 2, 0));
        s.cx = 3;
        s.cy = 1;
        s.rlower = 1;
        let mut ctx = screen_write_start(&mut s);
        ctx.flags = SCREEN_WRITE_SYNC;
        let drops = Rc::new(Cell::new(0));
        let mut ttyctx = tty_ctx::default();
        for reset in 1..=3 {
            let redraw_owner = DropCounter(drops.clone());
            ttyctx.redraw_cb = Some(Box::new(move |_| {
                let _ = &redraw_owner;
            }));
            let client_owner = DropCounter(drops.clone());
            ttyctx.set_client_cb = Some(Box::new(move |_, _| {
                let _ = &client_owner;
                0
            }));
            screen_write_initctx(&mut ctx, &mut ttyctx, 0, 0);
            assert_eq!(drops.get(), reset * 2);
            assert_eq!((ttyctx.sx, ttyctx.sy, ttyctx.ocx, ttyctx.ocy), (8, 2, 3, 1));
            assert!(grid_cells_equal(
                &ttyctx.style_ctx.defaults,
                &grid_default_cell
            ));
            assert!(ttyctx.set_client_cb.is_none());
        }
        screen_write_stop(ctx);
    }
}

#[cfg(test)]
mod write_cell_tests {
    use super::{
        grid_cells_equal, grid_default_cell, grid_view_get_cell, grid_view_set_cell,
        grid_view_set_padding, screen_write_overwrite,
    };
    use crate::grid::grid_create;

    #[test]
    fn overwriting_wide_cells_clears_surrounding_padding_and_preserves_backgrounds() {
        for (cx, width, cleared) in [
            (1, 3, vec![0, 1, 4]),
            (0, 1, vec![1]),
            (3, 1, vec![4]),
            (2, 3, vec![]),
        ] {
            let mut gd = grid_create(8, 1, 0);
            for x in 0..8 {
                let mut cell = grid_default_cell;
                cell.data.data[0] = b'A' + x as u8;
                cell.bg = 100 + x as i32;
                grid_view_set_cell(&mut gd, x, 0, &cell);
            }
            for x in [0, 3] {
                let mut cell = grid_default_cell;
                cell.data.data[..3].copy_from_slice("漢".as_bytes());
                cell.data.size = 3;
                cell.data.width = 2;
                cell.bg = 200 + x as i32;
                grid_view_set_cell(&mut gd, x, 0, &cell);
                grid_view_set_padding(&mut gd, x + 1, 0, cell.bg);
            }
            let before: Vec<_> = (0..8)
                .map(|x| {
                    let mut cell = grid_default_cell;
                    grid_view_get_cell(&gd, x, 0, &mut cell);
                    cell
                })
                .collect();
            assert_eq!(
                screen_write_overwrite(&mut gd, cx, 0, &before[cx as usize], width),
                (!cleared.is_empty()) as i32,
            );
            for x in 0..8 {
                let mut after = grid_default_cell;
                grid_view_get_cell(&gd, x, 0, &mut after);
                let mut expected = before[x as usize];
                if cleared.contains(&x) {
                    let bg = expected.bg;
                    expected = grid_default_cell;
                    expected.bg = bg;
                }
                assert!(
                    grid_cells_equal(&after, &expected),
                    "cursor {cx}, width {width}, cell {x}"
                );
            }
        }
    }
}

#[cfg(test)]
mod write_row_tests {
    use super::{
        CLEAR, screen, screen_write_citem, screen_write_collect_insert,
        screen_write_collect_scroll, screen_write_collect_trim, screen_write_current_item,
        screen_write_free_list, screen_write_make_list, screen_write_start, screen_write_stop,
        u_int,
    };

    #[test]
    fn scrolling_a_region_moves_rows_and_resize_rebuilds_the_owned_slice() {
        let mut s = screen::empty();
        s.grid = Some(crate::grid::grid_create(4, 5, 0));
        s.rupper = 1;
        s.rlower = 3;
        screen_write_make_list(&mut s);
        let mut allocations = Vec::new();
        for (index, row) in s.write_rows_mut().iter_mut().enumerate() {
            row.data.resize_with(4, || b'A' + index as u8);
            allocations.push(row.data.as_ptr());
            let mut item = Box::<screen_write_citem>::default();
            item.bg = index as u_int;
            row.items.push_back(item);
        }
        let mut ctx = screen_write_start(&mut s);
        screen_write_collect_scroll(&mut ctx, 99);
        allocations[1..=3].rotate_left(1);
        for (index, &expected) in [0, 2, 3, 99, 4].iter().enumerate() {
            ctx.with_screen(|s| {
                let row = &s.write_rows()[index];
                assert_eq!(row.data.as_ptr(), allocations[index]);
                let item = row.items.front().unwrap();
                assert_eq!(item.bg, expected);
                assert!(row.items.get(1).is_none());
            });
        }
        ctx.with_screen(|s| assert_eq!(s.write_rows()[3].data[0], b'B'));
        ctx.with_screen(|s| {
            let item = s.write_rows()[3].items.front().unwrap();
            assert_eq!((item.x, item.used, item.type_0), (0, 4, CLEAR));
        });

        ctx.with_screen_mut(|s| s.rupper = 2);
        ctx.with_screen_mut(|s| s.rlower = 2);
        screen_write_collect_scroll(&mut ctx, 100);
        ctx.with_screen(|s| assert_eq!(s.write_rows()[2].data.as_ptr(), allocations[2]));
        ctx.with_screen(|s| assert_eq!(s.write_rows()[2].items.front().unwrap().bg, 100));

        screen_write_stop(ctx);

        crate::screen::screen_resize(&mut s, 6, 3, 0);
        assert_eq!(s.write_rows().len(), 3);
        assert!(s
            .write_rows()
            .iter()
            .all(|row| row.data.is_empty() && row.items.is_empty()));
        screen_write_free_list(&mut s);
        assert!(s.write_list.is_none());

        screen_write_make_list(&mut s);
        s.write_rows_mut()[0].data.resize_with(6, || 1);
        s.write_rows_mut()[0]
            .items
            .push_back(Box::default());
        let moved = s;
        drop(moved);
    }

    #[test]
    fn scroll_moves_text_owners_and_tears_down_rows() {
        let mut s: screen = screen::empty();
        s.grid = Some(crate::grid::grid_create(4, 3, 0));
        s.rupper = 0;
        s.rlower = 2;
        screen_write_make_list(&mut s);
        let mut pointers = Vec::new();
        for y in 0..3 {
            let row = &mut s.write_rows_mut()[y];
            row.data.resize_with(4, || b'A' + y as u8);
            pointers.push(row.data.as_ptr());
        }
        let mut ctx = screen_write_start(&mut s);
        for _ in 0..4 {
            screen_write_collect_scroll(&mut ctx, 8);
            pointers.rotate_left(1);
            for (y, pointer) in pointers.iter().enumerate() {
                ctx.with_screen(|s| assert_eq!(s.write_rows()[y].data.as_ptr(), *pointer));
            }
        }
        ctx.with_screen_mut(|s| s.write_rows_mut()[0].items.clear());
        for (x, used, wrapped) in [(0, 10, 1), (3, 3, 0)] {
            let item = screen_write_current_item(&mut ctx.item);
            item.x = x;
            item.used = used;
            item.wrapped = wrapped;
            screen_write_collect_insert(&mut ctx);
        }
        let intervals: Vec<_> = ctx.with_screen(|s| {
            s.write_rows()[0]
                .items
                .iter()
                .map(|item| (item.x, item.used, item.wrapped))
                .collect()
        });
        assert_eq!(intervals, [(0, 3, 1), (3, 3, 0), (6, 4, 0)]);
        ctx.with_screen_mut(|s| {
            let items = &mut s.write_rows_mut()[0].items;
            let (tail, wrapped) = screen_write_collect_trim(items, 0, 8);
            assert!(wrapped);
            assert_eq!(
                (items.get(tail).unwrap().x, items.get(tail).unwrap().used),
                (8, 2)
            );
            screen_write_collect_trim(items, 9, 1);
            assert_eq!(
                (items.get(tail).unwrap().x, items.get(tail).unwrap().used),
                (8, 1)
            );
            screen_write_collect_trim(items, 0, 20);
            assert!(items.is_empty());
        });
        screen_write_stop(ctx);
        screen_write_free_list(&mut s);
        assert!(s.write_list.is_none());
    }
}
