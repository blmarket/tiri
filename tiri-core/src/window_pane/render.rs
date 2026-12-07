//! Pane rendering operations. Model access ends before terminal or format callbacks.
use crate::shared::display::visible_range;
use super::{
    PANE_STYLECHANGED, Rc, RefCell, WINDOW_PANE_NO_MODE, Window, WindowPane, grid_cell, log_debug,
    screen, screen_init, server_redraw_window_borders, style_set_scrollbar_style_from_option,
    u_int, utf8_data, window_pane, window_pane_mode, window_pane_send_resize,
};
use crate::format::{format_create, format_defaults};
use crate::grid::grid_default_cell;
use crate::options::OptionsScope;
use crate::prompt::prompt_draw;
use crate::screen_redraw::{redraw_draw_ctx, REDRAW_SCROLLBAR_LEFT, REDRAW_STATUS_TOP};
use crate::screen_write::{screen_write_start, screen_write_stop};
use crate::shared::client::ClientRef;
use crate::shared::format::{FORMAT_NOJOBS, FORMAT_PANE};
use crate::shared::prompt::prompt_draw_data;
use crate::shared::redraw::redraw_span;
use crate::shared::style::style;
use crate::shared::tty::tty_style_ctx;
use crate::tty::tty_draw_line;
use crate::tty::{tty_cell, tty_cursor};
use crate::window_copy::window_copy_get_current_offset;

pub(super) fn refresh_scrollbar_style(pane: &Rc<RefCell<window_pane>>) {
    let mut updated = pane.borrow().scrollbar_style;
    style_set_scrollbar_style_from_option(&mut updated, &OptionsScope::Pane(Rc::downgrade(pane)));
    pane.borrow_mut().scrollbar_style = updated;
}

pub(super) fn is_obscured(pane: &Rc<RefCell<window_pane>>) -> bool {
    let (sx, sy, xoff, yoff) = pane.geometry();
    let window = pane.window_observer().upgrade().expect("live pane parent");
    let (wsx, wsy) = window.logical_size();
    let outside = xoff < 0
        || yoff < 0
        || (xoff as u32).wrapping_add(sx) > wsx
        || (yoff as u32).wrapping_add(sy) > wsy;
    drop(window);
    outside
}

pub(super) fn alternate_screen_changed(pane: &Rc<RefCell<window_pane>>, entered: bool) {
    let pending = !pane.borrow().resize_queue.is_empty();
    if entered {
        let timer = {
            let mut state = pane.borrow_mut();
            state.clear_resizes(false);
            state.resize_timer.take()
        };
        drop(timer);
    }
    let window = pane.window_observer().upgrade().expect("live pane parent");
    window.refit();
    if entered && (pending || !pane.borrow().resize_queue.is_empty()) {
        let (sx, sy, _, _) = pane.geometry();
        window_pane_send_resize(&pane.borrow(), sx, sy);
        pane.borrow_mut().clear_resizes(false);
    }
    server_redraw_window_borders(&window);
    drop(window);
}

fn apply_style(cell: &mut grid_cell, parsed: style) {
    if parsed.gc.fg != 8 {
        cell.fg = parsed.gc.fg;
    }
    if parsed.gc.bg != 8 {
        cell.bg = parsed.gc.bg;
    }
    if parsed.gc.us != 8 {
        cell.us = parsed.gc.us;
    }
    cell.attr |= parsed.gc.attr;
}

pub(super) fn default_colours(pane: &Rc<RefCell<window_pane>>) -> (grid_cell, u32) {
    if pane.borrow().flags & PANE_STYLECHANGED != 0 {
        log_debug(format_args!("%{}: style changed", pane.id()));
        pane.borrow_mut().flags &= !PANE_STYLECHANGED;
        let mut context =
            format_create(None, None, (FORMAT_PANE | pane.id()) as i32, FORMAT_NOJOBS);
        format_defaults(&mut context, None, None, refbox::Weak::new(), Some(pane));
        for (key, active) in [(c"window-active-style", true), (c"window-style", false)] {
            let (fg, bg) = {
                let palette = pane.borrow_palette();
                (palette.fg, palette.bg)
            };
            let mut cell = grid_cell {
                fg,
                bg,
                ..grid_default_cell
            };
            {
                let mut state = pane.borrow_mut();
                if active {
                    state.cached_active_gc = cell;
                } else {
                    state.cached_gc = cell;
                }
            }
            let parsed = crate::style::style_resolve_with_options(
                key,
                Some(&mut context),
                &OptionsScope::Pane(Rc::downgrade(pane)),
            )
            .unwrap_or_else(|| {
                let mut style = style::default();
                crate::style::style_set(&mut style, &grid_default_cell);
                style
            });
            apply_style(&mut cell, parsed);
            let mut state = pane.borrow_mut();
            if active {
                state.cached_active_gc = cell;
                state.cached_active_dim = parsed.dim as u32;
            } else {
                state.cached_gc = cell;
                state.cached_dim = parsed.dim as u32;
            }
        }
        drop(context);
    }
    let window = pane.window_observer().upgrade().expect("live pane parent");
    let active = window.active_pane().ptr_eq(&Rc::downgrade(pane));
    drop(window);
    let state = pane.borrow();
    let mut cell = grid_default_cell;
    cell.fg = if active && state.cached_active_gc.fg != 8 {
        state.cached_active_gc.fg
    } else {
        state.cached_gc.fg
    };
    cell.bg = if active && state.cached_active_gc.bg != 8 {
        state.cached_active_gc.bg
    } else {
        state.cached_gc.bg
    };
    (
        cell,
        if active {
            state.cached_active_dim
        } else {
            state.cached_dim
        },
    )
}

pub(super) fn draw_line(
    pane: &Rc<RefCell<window_pane>>,
    client: &ClientRef,
    source: (u32, u32),
    width: u32,
    destination: (u32, u32),
    status: bool,
) {
    let (defaults, dim) = if status {
        (grid_default_cell, 0)
    } else {
        pane.default_colours()
    };
    // Take the screen out of its owner so terminal callbacks can reach the
    // pane while it draws; put it back afterwards.
    let take = |screen: &mut screen| std::mem::take(screen);
    let selected = if status {
        take(&mut pane.borrow_mut().status_screen)
    } else {
        pane.borrow_mut()
            .with_screen_mut(take)
            .expect("displayed pane screen")
    };
    let context = tty_style_ctx {
        defaults,
        dim,
        palette: crate::shared::tty::PaletteSource::Pane(Rc::downgrade(pane)),
        hyperlinks: selected.hyperlinks.clone(),
    };
    let (px, py) = source;
    let (x, y) = destination;
    let available = selected.grid().sx.saturating_sub(px);
    if available != 0 {
        tty_draw_line(
            client,
            &selected,
            px,
            py,
            width.min(available),
            x,
            y,
            (!status).then_some(&context),
        );
    }
    let put = |screen: &mut screen| *screen = selected;
    if status {
        put(&mut pane.borrow_mut().status_screen);
    } else {
        pane.borrow_mut()
            .with_screen_mut(put)
            .expect("displayed pane screen");
    }
}

pub(super) fn draw_scrollbar(
    pane_owner: &Rc<RefCell<window_pane>>,
    client_owner: &ClientRef,
    span: &redraw_span,
    mut x: u32,
    mut y: u32,
    mut n: u32,
) {
    let sb_style = pane_owner.borrow().scrollbar_style;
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
    let mut slgc: grid_cell = grid_cell {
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
    let mut pad_gc: grid_cell = grid_cell {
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
    let mut pct_view: ::core::ffi::c_double = 0.;
    let mut total_height: u_int = 0;
    let mut slider_h: u_int = 0;
    let mut slider_y: u_int = 0;
    let mut sb_h: u_int = span.data.scrollbar().height;
    let mut sb_y: u_int = span.data.scrollbar().y;
    let mut i: u_int = 0;
    let mut off: u_int = 0;
    let mut sb_w: u_int = 0;
    let mut sb_pad: u_int = 0;
    let mode = window_pane_mode(&pane_owner.borrow());
    if mode == WINDOW_PANE_NO_MODE {
        total_height = pane_owner
            .borrow()
            .with_screen(|screen| screen.grid().sy.wrapping_add(screen.grid().hsize))
            .expect("displayed pane screen");
        if total_height == 0 as u_int {
            return;
        }
        pct_view = sb_h as ::core::ffi::c_double / total_height as ::core::ffi::c_double;
        slider_h = (sb_h as ::core::ffi::c_double * pct_view) as u_int;
        slider_y = sb_h.wrapping_sub(slider_h);
    } else {
        if pane_owner.borrow().modes.is_empty() {
            return;
        }
        let Some((cm_y, cm_size)) = window_copy_get_current_offset(pane_owner) else {
            return;
        };
        total_height = (cm_size as u_int).wrapping_add(sb_h);
        if total_height == 0 as u_int {
            return;
        }
        pct_view = sb_h as ::core::ffi::c_double / total_height as ::core::ffi::c_double;
        slider_h = (sb_h as ::core::ffi::c_double * pct_view) as u_int;
        slider_y = (sb_h.wrapping_add(1 as u_int) as ::core::ffi::c_double
            * (cm_y as ::core::ffi::c_double / total_height as ::core::ffi::c_double))
            as u_int;
    }
    if slider_h < 1 as u_int {
        slider_h = 1 as u_int;
    }
    if slider_y >= sb_h {
        slider_y = sb_h.wrapping_sub(1 as u_int);
    }
    {
        let mut pane = pane_owner.borrow_mut();
        pane.sb_slider_y = slider_y;
        pane.sb_slider_h = slider_h;
    }
    gc = sb_style.gc;
    slgc = gc;
    slgc.fg = gc.bg;
    slgc.bg = gc.fg;
    pad_gc = pane_owner.default_colours().0;
    sb_w = sb_style.width as u_int;
    sb_pad = sb_style.pad as u_int;
    off = x.wrapping_sub(span.x);
    {
        let terminal = &(client_owner);
        tty_cursor(terminal, x, y)
    };
    let mut current_block_40: u64;
    i = 0 as u_int;
    while i < n {
        if span.data.scrollbar().flags & REDRAW_SCROLLBAR_LEFT != 0 {
            if off.wrapping_add(i) >= sb_w && off.wrapping_add(i) < sb_w.wrapping_add(sb_pad) {
                tty_cell(client_owner, &pad_gc, None);
                current_block_40 = 3437258052017859086;
            } else {
                current_block_40 = 7828949454673616476;
            }
        } else if off.wrapping_add(i) < sb_pad {
            tty_cell(client_owner, &pad_gc, None);
            current_block_40 = 3437258052017859086;
        } else {
            current_block_40 = 7828949454673616476;
        }
        if current_block_40 == 7828949454673616476 {
            let gcp = if sb_y >= slider_y && sb_y < slider_y.wrapping_add(slider_h) {
                &slgc
            } else {
                &gc
            };
            tty_cell(client_owner, gcp, None);
        }
        i = i.wrapping_add(1);
    }
}

pub(super) fn draw_images(
    wp_owner: &Rc<RefCell<window_pane>>,
    dctx: &redraw_draw_ctx<'_>,
) {
    let Some(client) = dctx.scene.c.upgrade() else {
        return;
    };
    let (pane_sx, pane_sy, xoff, yoff) = wp_owner.geometry();
    let (sixel, kitty) = {
        let pane = wp_owner.borrow();
        if !pane.modes.is_empty() {
            return;
        }
        (
            pane.base.sixel_images.clone(),
            pane.base.kitty_images.clone(),
        )
    };
    if sixel.is_empty() && kitty.is_empty() {
        return;
    }
    let ox = dctx.scene.ox as i32;
    let oy = dctx.scene.oy as i32;
    let y_base = if dctx.flags & REDRAW_STATUS_TOP != 0 {
        dctx.status_lines as i32
    } else {
        0
    };
    for img in sixel {
        if img.x >= pane_sx || img.y >= pane_sy {
            continue;
        }
        let sx = xoff + img.x as i32 - ox;
        let sy = yoff + img.y as i32 - oy + y_base;
        if sx >= 0 && sy >= 0 {
            crate::tty::tty_emit_image(
                &client,
                crate::tty::ImageProtocol::Sixel,
                Some((sx as u_int, sy as u_int)),
                &img.seq,
            );
        }
    }
    for img in kitty {
        let has_visible = img.placements.iter().any(|p| {
            p.x < pane_sx
                && p.y < pane_sy as i32
                && p.y.saturating_add(p.rows.max(1) as i32) > 0
        });
        if !has_visible {
            continue;
        }
        if crate::tty::tty_has_placed_kitty(&client, img.outer_id) {
            let del = format!("\x1B_Ga=d,d=i,i={},q=2\x1B\\", img.outer_id);
            crate::tty::tty_emit_image(
                &client,
                crate::tty::ImageProtocol::Kitty,
                None,
                del.as_bytes(),
            );
        } else {
            let stream = img.format_transmit_stream();
            crate::tty::tty_emit_image(&client, crate::tty::ImageProtocol::Kitty, None, &stream);
        }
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
            let sx = xoff + p.x as i32 - ox;
            let sy = yoff + emit_y as i32 - oy + y_base;
            if sx < 0 || sy < 0 {
                continue;
            }
            let seq = p.format_seq_clipped(
                img.outer_id,
                img.pixel_size,
                clip_top,
                visible_rows,
                visible_cols,
            );
            crate::tty::tty_emit_image(
                &client,
                crate::tty::ImageProtocol::Kitty,
                Some((sx as u_int, sy as u_int)),
                &seq,
            );
        }
    }
}

pub(super) fn draw_prompt(wp_owner: &Rc<RefCell<window_pane>>, dctx: &mut redraw_draw_ctx<'_>) {
    let prompt = wp_owner
        .borrow()
        .prompt
        .as_ref()
        .map(|prompt| prompt.downgrade());
    let (pane_width, pane_height, xoff, yoff) = wp_owner.geometry();
    let scene = dctx.scene;
    let Some(client_owner) = scene.c.upgrade() else {
        return;
    };
    let _c: Option<ClientRef> = Some(client_owner.clone());
    let mut screen: screen = screen::empty();
    let mut ox: ::core::ffi::c_int = scene.ox as ::core::ffi::c_int;
    let mut oy: ::core::ffi::c_int = scene.oy as ::core::ffi::c_int;
    let mut sx: ::core::ffi::c_int = scene.sx as ::core::ffi::c_int;
    let mut sy: ::core::ffi::c_int = scene.sy as ::core::ffi::c_int;
    let mut line: ::core::ffi::c_int = 0;
    let mut cy: ::core::ffi::c_int = 0;
    let mut px: ::core::ffi::c_int = 0;
    let mut offset: ::core::ffi::c_int = 0;
    let mut width: ::core::ffi::c_int = 0;
    let mut wy: ::core::ffi::c_int = 0;
    if prompt.is_none() || pane_width == 0 as u_int || pane_height == 0 as u_int {
        return;
    }
    if !dctx.flags & REDRAW_STATUS_TOP != 0 {
        wy = yoff + pane_height as ::core::ffi::c_int - 1 as ::core::ffi::c_int;
    } else {
        wy = yoff;
    }
    if wy < oy || wy >= oy + sy {
        return;
    }
    line = wy - oy;
    if dctx.flags & REDRAW_STATUS_TOP != 0 {
        cy = dctx.status_lines.wrapping_add(line as u_int) as ::core::ffi::c_int;
    } else {
        cy = line;
    }
    if xoff + pane_width as ::core::ffi::c_int <= ox || xoff >= ox + sx {
        return;
    }
    if xoff < ox {
        offset = ox - xoff;
        px = 0 as ::core::ffi::c_int;
    } else {
        offset = 0 as ::core::ffi::c_int;
        px = xoff - ox;
    }
    width = pane_width.wrapping_sub(offset as u_int) as ::core::ffi::c_int;
    if px + width > sx {
        width = sx - px;
    }
    screen_init(&mut screen, pane_width, 1 as u_int, 0 as u_int);
    let mut ctx = screen_write_start(&mut screen);
    let pdd = prompt_draw_data {
        area_x: 0 as u_int,
        area_width: pane_width,
        prompt_line: 0 as u_int,
    };
    let prompt_cx = prompt_draw(
        &prompt
            .as_ref()
            .expect("active prompt")
            .try_borrow_mut()
            .expect("unborrowed prompt"),
        &mut ctx,
        pdd,
    );
    wp_owner.borrow_mut().prompt_cx = prompt_cx;
    screen_write_stop(ctx);
    {
        let terminal = &(client_owner);
        tty_draw_line(
            terminal,
            &screen,
            offset as u_int,
            0 as u_int,
            width as u_int,
            px as u_int,
            cy as u_int,
            None,
        );
    };
    drop(screen);
}

pub(super) fn visible_ranges(
    base_wp: Option<&Rc<RefCell<window_pane>>>,
    mut px: ::core::ffi::c_int,
    py: ::core::ffi::c_int,
    mut width: u_int,
    ranges: &mut Vec<visible_range>,
) {
    ranges.clear();
    if py < 0 || width == 0 {
        return;
    }
    if px < 0 {
        if -px as u_int >= width {
            return;
        }
        width = width.wrapping_sub(-px as u_int);
        px = 0;
    }
    let Some(base_wp) = base_wp else {
        ranges.push(visible_range {
            px: px as u_int,
            nx: width,
        });
        return;
    };

    let window = base_wp
        .window_observer()
        .upgrade()
        .expect("live pane parent");
    let window_size = window.logical_size();
    if py as u_int >= window_size.1 || px as u_int >= window_size.0 {
        return;
    }
    if (px as u_int).wrapping_add(width) > window_size.0 {
        width = window_size.0.wrapping_sub(px as u_int);
    }
    ranges.push(visible_range {
        px: px as u_int,
        nx: width,
    });
    for floating in window
        .pane_snapshot()
        .iter()
        .filter_map(std::rc::Weak::upgrade)
        .filter(|pane| {
            pane.is_floating()
                && pane.is_visible()
                && !window.zoomed_pane().ptr_eq(&Rc::downgrade(pane))
        })
    {
        if Rc::ptr_eq(&floating, base_wp) {
            continue;
        }
        let (left, top, width, height) = floating.outer_geometry();
        if py < top || py >= top + height as i32 {
            continue;
        }
        let left = left.max(0) as u32;
        let right = left.saturating_add(width);
        let mut index = 0;
        while index < ranges.len() {
            let range = ranges[index];
            let end = range.px.saturating_add(range.nx);
            let before = range.px < left;
            let after = end > right;
            if end <= left || range.px >= right {
                index += 1;
            } else if before && after {
                ranges[index].nx = left - range.px;
                ranges.insert(
                    index + 1,
                    visible_range {
                        px: right,
                        nx: end - right,
                    },
                );
                index += 2;
            } else if before {
                ranges[index].nx = left - range.px;
                index += 1;
            } else if after {
                ranges[index] = visible_range {
                    px: right,
                    nx: end - right,
                };
                index += 1;
            } else {
                ranges.remove(index);
            }
        }
    }
}
