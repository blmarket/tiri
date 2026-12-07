use super::input::TerminalInput;
use super::model::{
    TERM_256COLOURS, TERM_DECFRA, TERM_DECSLRM, TERM_INVALIDMS, TERM_NOAM, TERM_RGBCOLOURS,
    TERM_SIXEL, TERM_VT100LIKE, TTY_ALL_REQUEST_FLAGS, TTY_BLOCK, TTY_BLOCK_INTERVAL, TTY_FREEZE,
    TTY_HAVEDA, TTY_HAVEDA2, TTY_HAVEKITTY, TTY_HAVESYNC, TTY_HAVEXDA, TTY_NOBLOCK, TTY_NOCURSOR,
    TTY_OPENED, TTY_OSC52QUERY, TTY_QUERY_TIMEOUT, TTY_REQUEST_LIMIT, TTY_STARTED, TTY_TIMER,
    TTY_WAITBG, TTY_WAITFG, TTY_WINSIZEQUERY, TTY_XTERMJS, terminal_set, terminal_value, tty,
    tty_term,
};
use super::output::{
    terminal_term, tty_add, tty_attributes, tty_cursor, tty_cursor_pane,
    tty_cursor_pane_unless_wrap, tty_default_attributes, tty_emulate_repeat,
    tty_force_cursor_colour, tty_invalidate, tty_margin, tty_margin_off, tty_margin_pane, tty_putc,
    tty_putcode, tty_putcode_i, tty_putcode_ii, tty_putn, tty_putn_xtermjs_wide, tty_puts,
    tty_region, tty_region_pane, tty_repeat_space, tty_sync_start, tty_xtermjs_ambiguous_wide,
};
use crate::options::OptionsScope;
use crate::reactor::Timer;
use crate::server_client::ClientRegistry;
use crate::winlink::winlink_window;

use super::acs::{tty_acs_needed, tty_acs_reverse_get};
use super::draw::tty_draw_line;
use super::keys::{tty_keys_build, tty_keys_free, tty_keys_next, ColourReport};
use crate::format::bytes::format_message_with;
use crate::grid::grid_default_cell;
use crate::log::{fatalx, log_cstr, log_debug};
use crate::options::options_get_number;
use crate::reactor;
use crate::server_client::Client as _;
use crate::server_fn::server_redraw_client;
use crate::session::Session;
use crate::shared::abi::{cc_t, size_t, tcflag_t, time_t, u_char, u_int, u_short};
use crate::shared::client::{ClientRef, ClientWeak};
use crate::shared::client::{
    CLIENT_ALLREDRAWFLAGS, CLIENT_REDRAWSTATUS, CLIENT_REDRAWWINDOW, CLIENT_SUSPENDED,
    CLIENT_TERMINAL, CLIENT_UTF8,
};
use crate::shared::display::{SCREEN_CURSOR_DEFAULT, visible_range, visible_ranges};
use crate::shared::grid::{GRID_ATTR_CHARSET, GRID_FLAG_PADDING, GRID_FLAG_TAB, grid_cell};
use crate::shared::limits::UINT_MAX;
use libc::{ICRNL, ONLCR, OPOST, TCSANOW, VMIN, VTIME};
use crate::shared::screen_write::screen_write_ctx;
use crate::shared::terminal::termios;
use crate::shared::tty::{
    TTYC_BCE, TTYC_BEL, TTYC_CLEAR, TTYC_CNORM, TTYC_COLORS, TTYC_CR, TTYC_CSR, TTYC_CUP, TTYC_DCH,
    TTYC_DCH1, TTYC_DL, TTYC_DL1, TTYC_DSBP, TTYC_DSEKS, TTYC_DSESC, TTYC_DSFCS, TTYC_DSMG,
    TTYC_E3, TTYC_ECH, TTYC_ED, TTYC_EL, TTYC_EL1, TTYC_ENACS, TTYC_ENBP, TTYC_ENEKS, TTYC_ENESC,
    TTYC_ENFCS, TTYC_ENMG, TTYC_ICH, TTYC_ICH1, TTYC_IL, TTYC_IL1, TTYC_IND, TTYC_INDN, TTYC_KMOUS,
    TTYC_MS, TTYC_RI, TTYC_RIN, TTYC_RMACS, TTYC_RMCUP, TTYC_RMKX, TTYC_SE, TTYC_SGR0, TTYC_SMCUP,
    TTYC_SMKX, TTYC_SS, tty_code_code, tty_ctx, tty_style_ctx, tty_window_view,
};
use crate::shared::tty::{
    TTY_CTX_CELL_INVALIDATE, TTY_CTX_INVISIBLE_PANES, TTY_CTX_OVERLAY_SYNC, TTY_CTX_PANE_OBSCURED,
    TTY_CTX_SYNC, TTY_CTX_WINDOW_BIGGER, TTY_CTX_WRAPPED,
};
use crate::shared::utf8::UTF8_SIZE;
use crate::shared::window::WindowRef;
use crate::status::status_line_size;
use crate::text::utf8::utf8_set;
use crate::tmux::setblocking;
use crate::tty::features::tty_apply_features;
use crate::tty::term::tty_term_owner_ptr;
use crate::tty::term::{
    tty_term_apply_overrides, tty_term_create, tty_term_flag, tty_term_has, tty_term_number,
    tty_term_string, tty_term_string_i, tty_term_string_ii, tty_term_string_ss,
};
use crate::window::Window;
use crate::window_pane::WindowPane;
use std::time::Duration;
use tiri_vt::base64;

use std::ffi::CStr;
use std::os::fd::AsFd;

use ::libc::{
    ECHO, ECHOCTL, ECHOE, ECHOKE, ECHONL, ECHOPRT, ICANON, IEXTEN, IGNBRK, IGNCR, IMAXBEL, INLCR,
    ISIG, ISTRIP, IXOFF, IXON, OCRNL, ONLRET, TCOFLUSH,
};

pub fn tty_init(owner: &ClientRef) -> ::core::ffi::c_int {
    let fd = owner.terminal_fd();
    tty_initialize_component(
        &mut owner.borrow_terminal_mut(),
        fd.as_ref().map(AsFd::as_fd),
    )
}

fn tty_initialize_component(terminal: &mut tty, fd: Option<std::os::fd::BorrowedFd<'_>>) -> i32 {
    let Some(fd) = fd.filter(|&fd| tiri_sys::terminal_attributes(fd).is_ok()) else {
        return -1;
    };
    *terminal = tty::empty();
    terminal.cstyle = SCREEN_CURSOR_DEFAULT;
    terminal.ccolour = -1;
    terminal.bg = -1;
    terminal.fg = terminal.bg;
    let Ok(attributes) = crate::shared::terminal::read_attributes(fd) else {
        return -1;
    };
    terminal.tio.0 = attributes;
    terminal.r.ensure(1);
    0
}
pub fn tty_resize(owner: &ClientRef) {
    let size = owner.query_terminal_size();
    let name = owner.name();
    {
        let terminal = owner;

        let (sx, sy, xpixel, ypixel) = if let Some(size) = size {
            let sx = u32::from(size.ws_col);
            let sy = u32::from(size.ws_row);
            let xpixel = u32::from(size.ws_xpixel).checked_div(sx).unwrap_or(0);
            let ypixel = u32::from(size.ws_ypixel).checked_div(sy).unwrap_or(0);
            if (xpixel == 0 || ypixel == 0)
                && terminal.borrow_terminal_mut().out.is_some()
                && terminal_value!(terminal, flags) & TTY_WINSIZEQUERY == 0
                && terminal
                    .borrow_terminal()
                    .term
                    .as_ref()
                    .is_some_and(|term| term.flags & TERM_VT100LIKE != 0)
            {
                tty_puts(terminal, c"\x1b[18t\x1b[14t");
                terminal_set!(terminal, flags, |=, TTY_WINSIZEQUERY);
            }
            (
                if sx == 0 { 80 } else { sx },
                if sy == 0 { 24 } else { sy },
                xpixel,
                ypixel,
            )
        } else {
            (80, 24, 0, 0)
        };
        log_debug(format_args!(
            "tty_resize: {} now {}x{} ({}x{})",
            log_cstr(name.as_deref().unwrap_or(c"(null)")),
            sx,
            sy,
            xpixel,
            ypixel
        ));
        tty_set_size(&mut terminal.borrow_terminal_mut(), sx, sy, xpixel, ypixel);
        tty_invalidate(terminal);
    };
}

pub fn tty_set_size(tty: &mut tty, sx: u_int, sy: u_int, xpixel: u_int, ypixel: u_int) {
    tty.sx = sx;
    tty.sy = sy;
    tty.xpixel = xpixel;
    tty.ypixel = ypixel;
}
fn tty_read_callback(owner: &ClientRef, result: std::io::Result<Vec<u8>>) {
    let name = owner.name();
    let bytes = match result {
        Ok(bytes) if !bytes.is_empty() => bytes,
        result => {
            if let Err(error) = result {
                log_debug(format_args!(
                    "{}: read error: {}",
                    log_cstr(name.as_deref().unwrap_or(c"(null)")),
                    error
                ));
            } else {
                log_debug(format_args!(
                    "{}: read closed",
                    log_cstr(name.as_deref().unwrap_or(c"(null)"))
                ));
            }
            drop(owner.borrow_terminal_mut().read_task.take());
            owner.lost();
            return;
        }
    };
    let nread = bytes.len();
    let size = {
        let mut terminal = owner.borrow_terminal_mut();
        let input = terminal.in_0.as_deref_mut().expect("open TTY buffer");
        let size = input.len();
        input.append(bytes);
        size
    };
    log_debug(format_args!(
        "{}: read {} bytes (already {})",
        log_cstr(name.as_deref().unwrap_or(c"(null)")),
        nread,
        size
    ));
    while tty_keys_next(owner) != 0 {}
}
fn tty_timer_callback(owner: &ClientRef) {
    let name = owner.name();
    let discarded = owner.borrow_terminal().discarded;
    log_debug(format_args!(
        "{}: {} discarded",
        log_cstr(name.as_deref().unwrap_or(c"(null)")),
        discarded
    ));
    owner.update_flags(CLIENT_ALLREDRAWFLAGS as u64, 0);
    (|terminal: &ClientRef| {
        terminal.record_terminal_discard(discarded);
        if terminal_value!(terminal, discarded)
            < 1_u32.wrapping_add(
                terminal_value!(terminal, sx).wrapping_mul(terminal_value!(terminal, sy)) / 8,
            ) as usize
        {
            terminal_set!(terminal, flags, &=, !TTY_BLOCK);
            tty_invalidate(terminal);
            return;
        }
        terminal_set!(terminal, discarded, =, 0);
        let timeout = Duration::from_micros(TTY_BLOCK_INTERVAL as u64);
        terminal.borrow_terminal_mut().timer = Some(
            Timer::new(
                timeout,
                tty_client_timer_callback(terminal, tty_timer_callback),
            )
            .expect("arm timer"),
        );
    })(owner);
}

fn tty_block_maybe(terminal: &ClientRef) -> bool {
    let size = terminal
        .borrow_terminal_mut()
        .out
        .as_ref()
        .expect("open TTY buffer")
        .len();
    if size == 0 {
        terminal_set!(terminal, flags, &=, !TTY_NOBLOCK);
    } else if terminal_value!(terminal, flags) & TTY_NOBLOCK != 0 {
        return false;
    }
    if size
        < 1_u32.wrapping_add(
            terminal_value!(terminal, sx)
                .wrapping_mul(terminal_value!(terminal, sy))
                .wrapping_mul(8),
        ) as usize
    {
        return false;
    }
    if terminal_value!(terminal, flags) & TTY_BLOCK != 0 {
        return true;
    }
    terminal_set!(terminal, flags, |=, TTY_BLOCK);
    log_debug(format_args!(
        "{}: can't keep up, {} discarded",
        log_cstr(terminal.name().as_deref().unwrap_or(c"(null)")),
        size
    ));
    {
        let mut term = terminal.borrow_terminal_mut();
        let out = term.out.as_mut().expect("open TTY buffer");
        out.advance(size.min(out.len()));
    }
    terminal.record_terminal_discard(size);
    terminal_set!(terminal, discarded, =, 0);
    let timeout = Duration::from_micros(TTY_BLOCK_INTERVAL as u64);
    terminal.borrow_terminal_mut().timer = Some(
        Timer::new(
            timeout,
            tty_client_timer_callback(terminal, tty_timer_callback),
        )
        .expect("arm timer"),
    );
    true
}

fn tty_write_callback(owner: &ClientRef, result: std::io::Result<usize>) {
    (|terminal: &ClientRef| {
        let size = terminal
            .borrow_terminal_mut()
            .out
            .as_ref()
            .expect("open TTY buffer")
            .len();
        let Ok(written) = result else { return };
        {
            let mut term = terminal.borrow_terminal_mut();
            let out = term.out.as_mut().expect("open TTY buffer");
            out.advance(written.min(out.len()));
        }
        log_debug(format_args!(
            "{}: wrote {} bytes (of {})",
            log_cstr(terminal.name().as_deref().unwrap_or(c"(null)")),
            written,
            size
        ));
        if let Some(left) = terminal.acknowledge_terminal_redraw(written) {
            log_debug(format_args!(
                "{}: waiting for redraw, {} bytes left",
                log_cstr(terminal.name().as_deref().unwrap_or(c"(null)")),
                left
            ));
        } else if tty_block_maybe(terminal) {
            return;
        }
        if !terminal
            .borrow_terminal_mut()
            .out
            .as_ref()
            .expect("open TTY buffer")
            .is_empty()
        {
            tty_start_write(
                &mut terminal.borrow_terminal_mut(),
                std::rc::Rc::downgrade(terminal),
            );
        }
    })(owner);
}

fn tty_start_read(terminal: &mut tty, observer: ClientWeak) {
    let lease = terminal
        .io_fd
        .as_ref()
        .expect("open TTY descriptor")
        .try_clone();
    drop(terminal.read_task.take());
    terminal.read_task = Some(
        crate::reactor::task_start(move || {
            let source = tiri_rt::Io::new(lease?)?;
            Ok(async move {
                loop {
                    let mut bytes = vec![0; 65536];
                    let result = source.read(&mut bytes).await.map(|received| {
                        bytes.truncate(received.bytes);
                        bytes
                    });
                    let Some(owner) = observer.upgrade() else {
                        return;
                    };
                    tty_read_callback(&owner, result);
                    drop(owner);
                    reactor::yield_now().await;
                }
            })
        })
        .expect("start TTY input"),
    );
}

/// Wake the terminal's writer, starting it on first use. The writer keeps one
/// registration for the terminal's lifetime and parks while the output buffer
/// is empty, so a write needs no descriptor setup and copies its bytes when
/// the descriptor is already known to be writable. A failed write ends the
/// writer; the next queued output starts another.
pub(super) fn tty_start_write(terminal: &mut tty, observer: ClientWeak) {
    if terminal.write_task.is_some() {
        if let Some(wake) = terminal.write_wake.take() {
            wake.wake();
        }
        return;
    }
    terminal.write_wake = None;
    let lease = terminal
        .io_fd
        .as_ref()
        .expect("open TTY descriptor")
        .try_clone();
    terminal.write_task = Some(
        crate::reactor::task_start(move || {
            let source = tiri_rt::Io::new(lease?)?;
            Ok(async move {
                let mut write_buf = Vec::new();
                loop {
                    let has_data = std::future::poll_fn(|cx| {
                        let Some(owner) = observer.upgrade() else {
                            return std::task::Poll::Ready(false);
                        };
                        let mut terminal = owner.borrow_terminal_mut();
                        let out = terminal.out.as_ref().expect("open TTY buffer");
                        if !out.is_empty() {
                            out.copy_prefix_into(65536, &mut write_buf);
                            return std::task::Poll::Ready(true);
                        }
                        terminal.write_wake = Some(cx.local_waker().clone());
                        std::task::Poll::Pending
                    })
                    .await;
                    if !has_data {
                        return;
                    }
                    let buffers = [std::io::IoSlice::new(&write_buf)];
                    let result = source.write(&buffers, None).await;
                    let Some(owner) = observer.upgrade() else {
                        return;
                    };
                    let failed = result.is_err();
                    if failed {
                        drop(owner.borrow_terminal_mut().write_task.take());
                    }
                    tty_write_callback(&owner, result);
                    if failed {
                        return;
                    }
                }
            })
        })
        .expect("start TTY output"),
    );
}

pub(super) fn tty_client_timer_callback(
    owner: &ClientRef,
    callback: fn(&ClientRef),
) -> impl FnMut() {
    let observer = std::rc::Rc::downgrade(owner);
    move || {
        if let Some(owner) = observer.upgrade() {
            callback(&owner);
        }
    }
}

pub fn tty_open(owner: &ClientRef) -> Result<(), std::ffi::CString> {
    let (name, caps) = owner.terminal_description_source();
    let name = name.expect("terminal name is set during identify");
    let term = match tty_term_create(owner, &name, &caps) {
        Ok(term) => term,
        Err(error) => {
            tty_close(owner);
            return Err(error);
        }
    };
    {
        let terminal = owner;

        terminal_set!(terminal, term, =, Some(term));
        terminal_set!(terminal, flags, |=, TTY_OPENED);
        terminal_set!(terminal, flags, &=, !(TTY_NOCURSOR | TTY_FREEZE | TTY_BLOCK | TTY_TIMER));
        let fd = terminal.terminal_fd();
        terminal_set!(terminal, io_fd, =, fd);
        terminal_set!(terminal, in_0, =, Some(Box::new(TerminalInput::default())));
        terminal_set!(terminal, out, =, Some(Default::default()));
    };
    tty_start_tty(owner);
    tty_keys_build(&mut owner.borrow_terminal_mut());
    Ok(())
}
fn tty_start_timer_callback(owner: &ClientRef) {
    let name = owner.name();
    log_debug(format_args!(
        "{}: start timer fired",
        log_cstr(name.as_deref().unwrap_or(c"(null)"))
    ));
    let no_attributes =
        owner.borrow_terminal().flags & (TTY_HAVEDA | TTY_HAVEDA2 | TTY_HAVEXDA) == 0;
    if no_attributes {
        tty_update_features(owner);
    }
    let mut terminal = owner.borrow_terminal_mut();
    terminal.flags |= TTY_ALL_REQUEST_FLAGS;
    terminal.flags &= !(TTY_WAITBG | TTY_WAITFG);
}
fn tty_start_start_timer(tty: &ClientRef) {
    let tv = Duration::from_secs(TTY_QUERY_TIMEOUT as u64);
    log_debug(format_args!(
        "{}: start timer started",
        log_cstr(tty.name().as_deref().unwrap_or(c"(null)"))
    ));
    drop(tty.borrow_terminal_mut().start_timer.take());
    tty.borrow_terminal_mut().start_timer = Some(
        Timer::new(tv, tty_client_timer_callback(tty, tty_start_timer_callback))
            .expect("arm timer"),
    );
}
pub fn tty_start_tty(owner: &ClientRef) {
    {
        let tty = owner;

        let fd = tty.terminal_fd();

        let mut i: u_int = 0;
        if let Some(fd) = &fd {
            setblocking(fd.as_fd(), 0 as ::core::ffi::c_int);
        }
        tty_start_read(&mut tty.borrow_terminal_mut(), std::rc::Rc::downgrade(tty));
        let mut tio: termios = terminal_value!(tty, tio).0;
        tio.c_iflag &= !(IXON | IXOFF | ICRNL | INLCR | IGNCR | IMAXBEL | ISTRIP) as tcflag_t;
        tio.c_iflag |= IGNBRK as tcflag_t;
        tio.c_oflag &= !(OPOST | ONLCR | OCRNL | ONLRET) as tcflag_t;
        tio.c_lflag &=
            !(IEXTEN | ICANON | ECHO | ECHOE | ECHONL | ECHOCTL | ECHOPRT | ECHOKE | ISIG)
                as tcflag_t;
        tio.c_cc[VMIN] = 1 as cc_t;
        tio.c_cc[VTIME] = 0 as cc_t;
        if let Some(fd) = &fd {
            if crate::shared::terminal::set_attributes(fd.as_fd(), TCSANOW, &tio).is_ok() {
                let _ = tiri_sys::discard_terminal(fd.as_fd(), TCOFLUSH);
            }
        }
        if OptionsScope::GlobalServer.with_local(|oo| options_get_number(oo, c"clear-on-attach"))
            != 0
        {
            tty_putcode(tty, TTYC_SMCUP);
            tty_putcode(tty, TTYC_CLEAR);
        } else {
            tty_putcode_ii(
                tty,
                TTYC_CSR,
                0 as ::core::ffi::c_int,
                terminal_value!(tty, sy).wrapping_sub(1 as u_int) as ::core::ffi::c_int,
            );
            tty_putcode_ii(
                tty,
                TTYC_CUP,
                0 as ::core::ffi::c_int,
                terminal_value!(tty, sy).wrapping_sub(1 as u_int) as ::core::ffi::c_int,
            );
            if tty_term_has(&terminal_term(tty), TTYC_INDN) != 0 {
                tty_putcode_i(
                    tty,
                    TTYC_INDN,
                    terminal_value!(tty, sy).wrapping_add(1 as u_int) as ::core::ffi::c_int,
                );
            } else if tty_term_has(&terminal_term(tty), TTYC_IND) != 0 {
                i = 0 as u_int;
                while i < terminal_value!(tty, sy).wrapping_add(1 as u_int) {
                    tty_putcode(tty, TTYC_IND);
                    i = i.wrapping_add(1);
                }
            } else {
                tty_putcode(tty, TTYC_CLEAR);
            }
        }
        tty_putcode(tty, TTYC_SMKX);
        if {
            let utf8 = tty.flags() & CLIENT_UTF8 as u64 != 0;
            tty_acs_needed(Some(&*tty.borrow_terminal()), utf8)
        } != 0
        {
            log_debug(format_args!(
                "{}: using capabilities for ACS",
                log_cstr(tty.name().as_deref().unwrap_or(c"(null)"))
            ));
            tty_putcode(tty, TTYC_ENACS);
        } else {
            log_debug(format_args!(
                "{}: using UTF-8 for ACS",
                log_cstr(tty.name().as_deref().unwrap_or(c"(null)"))
            ));
        }
        tty_putcode(tty, TTYC_CNORM);
        if tty_term_has(&terminal_term(tty), TTYC_KMOUS) != 0 {
            tty_puts(tty, c"\x1B[?1000l\x1B[?1002l\x1B[?1003l");
            tty_puts(tty, c"\x1B[?1006l\x1B[?1005l");
        }
        if tty_term_has(&terminal_term(tty), TTYC_ENBP) != 0 {
            tty_putcode(tty, TTYC_ENBP);
        }
        if terminal_term(tty).flags & TERM_VT100LIKE != 0 {
            tty_puts(tty, c"\x1B[?2031h\x1B[?996n");
        }
        tty_start_start_timer(tty);
        terminal_set!(tty, flags, |=, TTY_STARTED);
        tty_invalidate(tty);
        if terminal_value!(tty, ccolour) != -(1 as ::core::ffi::c_int) {
            tty_force_cursor_colour(tty, -(1 as ::core::ffi::c_int));
        }
    };
    owner.reset_mouse_drag();
}
pub fn tty_send_requests(tty: &ClientRef) {
    if !terminal_value!(tty, flags) & TTY_STARTED != 0 {
        return;
    }
    if terminal_term(tty).flags & TERM_VT100LIKE != 0 {
        if !terminal_value!(tty, flags) & TTY_HAVEKITTY != 0 {
            tty_puts(tty, c"\x1B_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1B\\");
        }
        if !terminal_value!(tty, flags) & TTY_HAVEDA != 0 {
            tty_puts(tty, c"\x1B[c");
        }
        if !terminal_value!(tty, flags) & TTY_HAVEDA2 != 0 {
            tty_puts(tty, c"\x1B[>c");
        }
        if !terminal_value!(tty, flags) & TTY_HAVEXDA != 0 {
            tty_puts(tty, c"\x1B[>q");
        }
        if !terminal_value!(tty, flags) & TTY_HAVESYNC != 0 {
            tty_puts(tty, c"\x1B[?2026$p");
        }
        tty_puts(tty, c"\x1B]10;?\x1B\\\x1B]11;?\x1B\\");
        terminal_set!(tty, flags, |=, TTY_WAITBG | TTY_WAITFG);
    } else {
        terminal_set!(tty, flags, |=, TTY_ALL_REQUEST_FLAGS);
    }
    terminal_set!(tty, last_requests, =, crate::shared::time::unix_seconds(std::time::SystemTime::now()));
}
pub fn tty_repeat_requests(tty: &ClientRef, mut force: ::core::ffi::c_int) {
    let mut t: time_t = crate::shared::time::unix_seconds(std::time::SystemTime::now());
    let mut n: u_int = (t - terminal_value!(tty, last_requests)) as u_int;
    if !terminal_value!(tty, flags) & TTY_STARTED != 0 {
        return;
    }
    if force == 0 && n <= TTY_REQUEST_LIMIT as u_int {
        log_debug(format_args!(
            "{}: not repeating requests ({} seconds)",
            log_cstr(tty.name().as_deref().unwrap_or(c"(null)")),
            (n) as u32
        ));
        return;
    }
    log_debug(format_args!(
        "{}: {}repeating requests ({} seconds)",
        log_cstr(tty.name().as_deref().unwrap_or(c"(null)")),
        log_cstr(if force != 0 { c"(force) " } else { c"" }),
        (n) as u32
    ));
    terminal_set!(tty, last_requests, =, t);
    if terminal_term(tty).flags & TERM_VT100LIKE != 0 {
        tty_puts(tty, c"\x1B]10;?\x1B\\\x1B]11;?\x1B\\");
        terminal_set!(tty, flags, |=, TTY_WAITBG | TTY_WAITFG);
    }
    tty_start_start_timer(tty);
}
pub fn tty_stop_tty(owner: &ClientRef) {
    (|tty: &ClientRef| {
        let fd = tty.terminal_fd();

        if terminal_value!(tty, flags) & TTY_STARTED == 0 {
            return;
        }

        terminal_set!(tty, flags, &=, !TTY_STARTED);
        drop(tty.borrow_terminal_mut().start_timer.take());
        drop(tty.borrow_terminal_mut().clipboard_timer.take());
        drop(tty.borrow_terminal_mut().timer.take());
        terminal_set!(tty, flags, &=, !TTY_BLOCK);
        drop(tty.borrow_terminal_mut().read_task.take());
        drop(tty.borrow_terminal_mut().write_task.take());
        let Some(fd) = &fd else {
            return;
        };
        let fd = fd.as_fd();
        let Ok(ws) = crate::shared::terminal::read_size(fd) else {
            return;
        };
        let saved_termios = terminal_value!(tty, tio).0;
        if crate::shared::terminal::set_attributes(fd, TCSANOW, &saved_termios).is_err() {
            return;
        }
        tty_raw(
            fd,
            &tty_term_string_ii(
                &terminal_term(tty),
                TTYC_CSR,
                0 as ::core::ffi::c_int,
                ws.ws_row as ::core::ffi::c_int - 1 as ::core::ffi::c_int,
            ),
        );
        if {
            let utf8 = tty.flags() & CLIENT_UTF8 as u64 != 0;
            tty_acs_needed(Some(&*tty.borrow_terminal()), utf8)
        } != 0
        {
            tty_raw(fd, tty_term_string(&terminal_term(tty), TTYC_RMACS));
        }
        tty_raw(fd, tty_term_string(&terminal_term(tty), TTYC_SGR0));
        tty_raw(fd, tty_term_string(&terminal_term(tty), TTYC_RMKX));
        if OptionsScope::GlobalServer.with_local(|oo| options_get_number(oo, c"clear-on-attach"))
            != 0
        {
            tty_raw(fd, tty_term_string(&terminal_term(tty), TTYC_CLEAR));
        }
        if terminal_value!(tty, cstyle) as ::core::ffi::c_uint
            != SCREEN_CURSOR_DEFAULT as ::core::ffi::c_int as ::core::ffi::c_uint
        {
            if tty_term_has(&terminal_term(tty), TTYC_SE) != 0 {
                tty_raw(fd, tty_term_string(&terminal_term(tty), TTYC_SE));
            } else if tty_term_has(&terminal_term(tty), TTYC_SS) != 0 {
                tty_raw(
                    fd,
                    &tty_term_string_i(&terminal_term(tty), TTYC_SS, 0 as ::core::ffi::c_int),
                );
            }
        }
        if terminal_value!(tty, ccolour) != -(1 as ::core::ffi::c_int) {
            tty_raw(fd, tty_term_string(&terminal_term(tty), TTYC_CR));
        }
        tty_raw(fd, tty_term_string(&terminal_term(tty), TTYC_CNORM));
        if tty_term_has(&terminal_term(tty), TTYC_KMOUS) != 0 {
            tty_raw(fd, c"\x1B[?1000l\x1B[?1002l\x1B[?1003l");
            tty_raw(fd, c"\x1B[?1006l\x1B[?1005l");
        }
        if tty_term_has(&terminal_term(tty), TTYC_DSBP) != 0 {
            tty_raw(fd, tty_term_string(&terminal_term(tty), TTYC_DSBP));
        }
        tty_raw(fd, tty_term_string(&terminal_term(tty), TTYC_DSESC));
        tty_raw(fd, tty_term_string(&terminal_term(tty), TTYC_DSFCS));
        tty_raw(fd, tty_term_string(&terminal_term(tty), TTYC_DSEKS));
        if terminal_term(tty).flags & TERM_DECSLRM != 0 {
            tty_raw(fd, tty_term_string(&terminal_term(tty), TTYC_DSMG));
        }
        if OptionsScope::GlobalServer.with_local(|oo| options_get_number(oo, c"clear-on-attach"))
            != 0
        {
            tty_raw(fd, tty_term_string(&terminal_term(tty), TTYC_RMCUP));
        } else {
            tty_raw(fd, tty_term_string(&terminal_term(tty), TTYC_CLEAR));
        }
        if terminal_term(tty).flags & TERM_VT100LIKE != 0 {
            tty_raw(fd, c"\x1B[?2031l");
        }
        setblocking(fd, 1 as ::core::ffi::c_int);
    })(owner);
}
pub fn tty_close(owner: &ClientRef) {
    {
        let mut terminal = owner.borrow_terminal_mut();
        drop(terminal.key_timer.take());
    }
    tty_stop_tty(owner);
    let term = {
        let mut terminal = owner.borrow_terminal_mut();
        if terminal.flags & TTY_OPENED == 0 {
            return;
        }
        drop(terminal.read_task.take());
        drop(terminal.write_task.take());
        terminal.io_fd.take();
        terminal.in_0 = None;
        terminal.out = None;
        terminal.term.take()
    };
    if let Some(term) = term {
        drop(term);
    }
    let mut terminal = owner.borrow_terminal_mut();
    tty_keys_free(&mut terminal);
    terminal.flags &= !TTY_OPENED;
}
pub(super) fn tty_update_features(owner: &ClientRef) {
    let features = owner.terminal_feature_mask();
    let applied = {
        let mut terminal = owner.borrow_terminal_mut();
        tty_apply_features(
            terminal.term.as_deref_mut().expect("open terminal"),
            features,
        )
    };
    if applied.enable_utf8 {
        owner.update_flags(CLIENT_UTF8 as u64, 0);
    }
    {
        let tty = owner;

        if applied.changed {
            tty_term_apply_overrides(
                tty.borrow_terminal_mut()
                    .term
                    .as_deref_mut()
                    .expect("open terminal"),
            );
        }
        if terminal_term(tty).flags & TERM_DECSLRM != 0 {
            tty_putcode(tty, TTYC_ENMG);
        }
        if OptionsScope::GlobalServer.with_local(|oo| options_get_number(oo, c"extended-keys")) != 0
        {
            tty_putcode(tty, TTYC_ENEKS);
        }
        if OptionsScope::GlobalServer.with_local(|oo| options_get_number(oo, c"focus-events")) != 0
        {
            tty_putcode(tty, TTYC_ENFCS);
        }
        tty_putcode(tty, TTYC_ENESC);
    };
    server_redraw_client(owner);
    tty_invalidate(owner);
}
/// Stop the terminal and clear it before an external lock command runs.
pub fn tty_lock(owner: &ClientRef) {
    tty_stop_tty(owner);
    let Some(fd) = owner.terminal_fd() else {
        return;
    };
    let fd = fd.as_fd();
    for code in [TTYC_SMCUP, TTYC_CLEAR, TTYC_E3] {
        let output = tty_term_string(&terminal_term(owner), code).to_owned();
        tty_raw(fd, &output);
    }
}
pub fn tty_bell(owner: &ClientRef) {
    tty_putcode(owner, TTYC_BEL);
}
fn tty_raw(fd: std::os::fd::BorrowedFd<'_>, text: &CStr) {
    use std::future::{poll_fn, Future};
    use std::pin::pin;
    use std::task::Poll;
    let bytes = text.to_bytes();
    let borrowed = fd;
    let Ok(was_nonblocking) = tiri_sys::set_nonblocking(borrowed, true) else {
        return;
    };
    let _ = (|| -> std::io::Result<()> {
        let mut runtime = tiri_rt::Runtime::new()?;
        let (source, stop) = runtime.enter(|| -> std::io::Result<_> {
            let source = tiri_rt::Io::new(borrowed.try_clone_to_owned()?)?;
            let stop =
                tiri_rt::Sleep::new(std::time::Instant::now() + Duration::from_micros(500));
            Ok((source, stop))
        })?;
        runtime.block_on(async {
            let mut stop = pin!(stop);
            let send = async {
                let mut left = bytes;
                while !left.is_empty() {
                    let count = source.write(&[std::io::IoSlice::new(left)], None).await?;
                    if count == 0 {
                        return Err(std::io::ErrorKind::WriteZero.into());
                    }
                    left = &left[count..];
                }
                Ok(())
            };
            let mut send = pin!(send);
            poll_fn(|cx| {
                if let Poll::Ready(result) = send.as_mut().poll(cx) {
                    return Poll::Ready(result);
                }
                if stop.as_mut().poll(cx).is_ready() {
                    return Poll::Ready(Ok(()));
                }
                Poll::Pending
            })
            .await
        })?
    })();
    let _ = tiri_sys::set_nonblocking(borrowed, was_nonblocking);
}

/// The part of the terminal that shows `window`: the window's size, cut to the
/// terminal. A larger terminal shows the outside fill beyond it, as tmux does.
fn tty_window_frame(owner: &ClientRef, window: &WindowRef) -> (u32, u32) {
    let (wx, wy) = window.size();
    let (tx, ty) = owner.terminal_size();
    (tx.min(wx), ty.wrapping_sub(status_line_size(owner)).min(wy))
}
pub fn tty_window_bigger(owner: &ClientRef) -> ::core::ffi::c_int {
    let session = owner.attached_session().upgrade().expect("live session");
    let link = session.current_winlink();
    let window = winlink_window(&link).expect("current window");
    let (sx, sy) = window.logical_size();
    let (fx, fy) = tty_window_frame(owner, &window);
    (fx < sx || fy < sy) as i32
}
pub fn tty_window_offset(tty: &tty) -> tty_window_view {
    tty_window_view {
        bigger: tty.oflag != 0,
        ox: tty.oox,
        oy: tty.ooy,
        sx: tty.osx,
        sy: tty.osy,
    }
}
/// Where a view `view` cells long rests along one axis of a window `extent`
/// cells long. It rests on the stop nearest `previous` that shows the active
/// pane's `cell` (start, length) completely, so cursor movement inside a
/// visible pane never moves it. A view too short for the cell stays within
/// the cell and moves as little as it can to keep the cursor visible.
fn tty_follow_cell(
    stops: &[u32],
    (start, length): (u32, u32),
    view: u32,
    extent: u32,
    previous: u32,
    cursor: Option<u32>,
) -> u32 {
    let last = extent.saturating_sub(view);
    let end = start.saturating_add(length);
    if let Some(stop) = stops
        .iter()
        .copied()
        .filter(|&stop| stop <= start.min(last) && end <= stop.saturating_add(view))
        .min_by_key(|&stop| (stop.abs_diff(previous), stop))
    {
        return stop;
    }
    let first = start.min(last);
    let final_offset = end.saturating_sub(view).clamp(first, last);
    let mut offset = previous.clamp(first, final_offset);
    if let Some(cursor) = cursor {
        if cursor < offset {
            offset = cursor;
        } else if cursor >= offset.saturating_add(view) {
            offset = cursor.saturating_add(1).saturating_sub(view);
        }
    }
    offset.clamp(first, final_offset)
}
fn tty_window_offset1(owner: &ClientRef) -> tty_window_view {
    let session = owner.attached_session().upgrade().expect("live session");
    let link = session.current_winlink();
    let window = winlink_window(&link).expect("current window");
    let (sx, sy) = window.logical_size();
    let (fx, fy) = tty_window_frame(owner, &window);
    if fx >= sx && fy >= sy {
        owner.reset_pan(None);
        return tty_window_view {
            bigger: false,
            ox: 0,
            oy: 0,
            sx,
            sy,
        };
    }
    let mut view = tty_window_view {
        bigger: true,
        ox: 0,
        oy: 0,
        sx: fx,
        sy: fy,
    };
    if owner.apply_pan(&window, &mut view) {
        return view;
    }
    owner.reset_pan(None);
    let previous = tty_window_offset(&owner.borrow_terminal());
    let cells = window.pane_cells();
    let strip = cells
        .iter()
        .map(|(_, cell)| (cell.xoff as u32).saturating_add(cell.sx))
        .max()
        .unwrap_or(0);
    let content = strip.saturating_add(1).min(sx).max(view.sx);
    let active = window.active_pane().upgrade().and_then(|active| {
        cells
            .iter()
            .find(|(pane, _)| pane.ptr_eq(&std::rc::Rc::downgrade(&active)))
            .map(|&(_, cell)| (active.visible_cursor_in_window(), cell))
    });
    if let Some((cursor, cell)) = active {
        let stops = cells
            .iter()
            .map(|(_, cell)| cell.xoff as u32)
            .collect::<Vec<_>>();
        view.ox = tty_follow_cell(
            &stops,
            (cell.xoff as u32, cell.sx),
            view.sx,
            content,
            previous.ox,
            cursor.map(|(x, _)| x),
        );
        view.oy = tty_follow_cell(
            &[cell.yoff as u32],
            (cell.yoff as u32, cell.sy),
            view.sy,
            sy,
            previous.oy,
            cursor.map(|(_, y)| y),
        );
    }
    view.bigger = view.ox != 0 || view.oy != 0 || strip > view.sx || sy > view.sy;
    view
}
pub fn tty_update_window_offset(w_owner: &WindowRef) {
    let mut c: Option<ClientRef> = None;
    let mut registry_c_owner = ClientRegistry::first();
    c = registry_c_owner.clone();
    while !c.is_none() {
        if !c
            .as_ref()
            .expect("live client")
            .attached_session()
            .upgrade()
            .is_none()
            && c.as_ref()
                .expect("live client")
                .attached_session()
                .upgrade()
                .expect("live session")
                .current_winlink()
                .is_alive()
            && winlink_window(
                &c.as_ref()
                    .expect("live client")
                    .attached_session()
                    .upgrade()
                    .expect("live session")
                    .current_winlink(),
            )
            .is_some_and(|owner| WindowRef::ptr_eq(&owner, w_owner))
        {
            tty_update_client_offset(&c.clone().expect("live client"));
        }
        registry_c_owner =
            ClientRegistry::next(registry_c_owner.as_ref().expect("current registry client"));
        c = registry_c_owner.clone();
    }
}
pub fn tty_update_client_offset(owner: &ClientRef) {
    if owner.flags() & CLIENT_TERMINAL as u64 == 0 {
        return;
    }
    let view = tty_window_offset1(owner);
    let old = {
        let mut terminal = owner.borrow_terminal_mut();
        terminal.oflag = view.bigger as i32;
        tty_window_offset(&terminal)
    };
    if view.ox == old.ox && view.oy == old.oy && view.sx == old.sx && view.sy == old.sy {
        return;
    }
    log_debug(format_args!(
        "tty_update_client_offset: {} offset has changed ({},{} {}x{} -> {},{} {}x{})",
        log_cstr(owner.name().as_deref().unwrap_or(c"(null)")),
        old.ox,
        old.oy,
        old.sx,
        old.sy,
        view.ox,
        view.oy,
        view.sx,
        view.sy,
    ));
    {
        let mut terminal = owner.borrow_terminal_mut();
        terminal.oox = view.ox;
        terminal.ooy = view.oy;
        terminal.osx = view.sx;
        terminal.osy = view.sy;
    }
    owner.update_flags((CLIENT_REDRAWWINDOW | CLIENT_REDRAWSTATUS) as u64, 0);
}
fn tty_large_region(ctx: &tty_ctx) -> ::core::ffi::c_int {
    (ctx.orlower.wrapping_sub(ctx.orupper) >= ctx.sy.wrapping_div(2 as u_int)) as ::core::ffi::c_int
}
pub(super) fn tty_fake_bce(tty: &tty, gc: &grid_cell, mut bg: u_int) -> ::core::ffi::c_int {
    if tty_term_flag(
        tty_term_owner_ptr(&tty.term).expect("client has a terminal"),
        TTYC_BCE,
    ) != 0
    {
        return 0 as ::core::ffi::c_int;
    }
    if !(bg == 8 as u_int || bg == 9 as u_int)
        || !(gc.bg == 8 as ::core::ffi::c_int || gc.bg == 9 as ::core::ffi::c_int)
    {
        return 1 as ::core::ffi::c_int;
    }
    0 as ::core::ffi::c_int
}
fn tty_redraw_region(owner: &ClientRef, ctx: &tty_ctx, write: &screen_write_ctx) {
    let name = owner.name();
    let mut i: u_int = 0;
    if tty_large_region(ctx) != 0 || ctx.flags & TTY_CTX_PANE_OBSCURED != 0 {
        log_debug(format_args!(
            "{}: {} large region redraw",
            "tty_redraw_region",
            log_cstr(name.as_deref().unwrap_or(c"(null)"))
        ));
        ctx.redraw_cb.as_ref().expect("non-null redraw callback")(ctx);
        return;
    }
    log_debug(format_args!(
        "{}: {} small region redraw ({}-{})",
        "tty_redraw_region",
        log_cstr(name.as_deref().unwrap_or(c"(null)")),
        { ctx.orupper },
        { ctx.orlower }
    ));
    i = ctx.orupper;
    while i <= ctx.orlower {
        tty_draw_pane(owner, ctx, write, i);
        i = i.wrapping_add(1);
    }
}
fn tty_is_visible(
    ctx: &tty_ctx,
    mut px: u_int,
    mut py: u_int,
    mut nx: u_int,
    mut ny: u_int,
) -> ::core::ffi::c_int {
    let mut xoff: u_int = (ctx.rxoff as u_int).wrapping_add(px);
    let mut yoff: u_int = (ctx.ryoff as u_int).wrapping_add(py);
    if !ctx.flags & TTY_CTX_WINDOW_BIGGER != 0 {
        return 1 as ::core::ffi::c_int;
    }
    if xoff.wrapping_add(nx) <= ctx.wox
        || xoff >= ctx.wox.wrapping_add(ctx.wsx)
        || yoff.wrapping_add(ny) <= ctx.woy
        || yoff >= ctx.woy.wrapping_add(ctx.wsy)
    {
        return 0 as ::core::ffi::c_int;
    }
    1 as ::core::ffi::c_int
}
#[derive(Debug, PartialEq, Eq)]
struct tty_clamped_line {
    skip: u_int,
    x: u_int,
    y: u_int,
    width: u_int,
}

fn tty_clamp_line(ctx: &tty_ctx, px: u_int, py: u_int, nx: u_int) -> Option<tty_clamped_line> {
    let xoff = (ctx.rxoff as u_int).wrapping_add(px) as i32;
    if tty_is_visible(ctx, px, py, nx, 1) == 0 {
        return None;
    }
    let y = (ctx.yoff as u_int).wrapping_add(py).wrapping_sub(ctx.woy);
    let (skip, x, width) = if xoff >= ctx.wox as i32
        && (xoff as u_int).wrapping_add(nx) <= ctx.wox.wrapping_add(ctx.wsx)
    {
        (
            0,
            (ctx.xoff as u_int).wrapping_add(px).wrapping_sub(ctx.wox),
            nx,
        )
    } else if xoff < ctx.wox as i32
        && (xoff as u_int).wrapping_add(nx) > ctx.wox.wrapping_add(ctx.wsx)
    {
        (ctx.wox, 0, ctx.wsx)
    } else if xoff < ctx.wox as i32 {
        let skip = ctx.wox.wrapping_sub((ctx.xoff as u_int).wrapping_add(px));
        (skip, 0, nx.wrapping_sub(skip))
    } else {
        let x = (ctx.xoff as u_int).wrapping_add(px).wrapping_sub(ctx.wox);
        (0, x, ctx.wsx.wrapping_sub(x))
    };
    if width > nx {
        fatalx(|out| write!(out, "tty_clamp_line: x too big, {} > {}", width, nx));
    }
    Some(tty_clamped_line { skip, x, y, width })
}
fn tty_clear_line(
    owner: &ClientRef,
    defaults: &grid_cell,
    py: u_int,
    px: u_int,
    nx: u_int,
    bg: u_int,
) {
    let name = owner.name();
    log_debug(format_args!(
        "tty_clear_line: {}, {} at {},{}",
        log_cstr(name.as_deref().unwrap_or(c"(null)")),
        nx,
        px,
        py
    ));
    if nx == 0 {
        return;
    }
    let complete = (|tty: &ClientRef| {
        if !tty.clips_terminal_output() && tty_fake_bce(&tty.borrow_terminal(), defaults, bg) == 0 {
            if px.wrapping_add(nx) >= terminal_value!(tty, sx)
                && tty_term_has(&terminal_term(tty), TTYC_EL) != 0
            {
                tty_cursor(tty, px, py);
                tty_putcode(tty, TTYC_EL);
                return true;
            }
            if px == 0 as u_int && tty_term_has(&terminal_term(tty), TTYC_EL1) != 0 {
                tty_cursor(tty, px.wrapping_add(nx).wrapping_sub(1 as u_int), py);
                tty_putcode(tty, TTYC_EL1);
                return true;
            }
            if tty_term_has(&terminal_term(tty), TTYC_ECH) != 0 {
                tty_cursor(tty, px, py);
                tty_putcode_i(tty, TTYC_ECH, nx as ::core::ffi::c_int);
                return true;
            }
        }

        false
    })(owner);
    if complete {
        return;
    }
    tty_cursor(owner, px, py);
    tty_repeat_space(owner, nx);
}
fn tty_clear_pane_line(
    owner: &ClientRef,
    ctx: &tty_ctx,
    py: u_int,
    px: u_int,
    nx: u_int,
    bg: u_int,
) {
    let name = owner.name();
    log_debug(format_args!(
        "tty_clear_pane_line: {}, {} at {},{}",
        log_cstr(name.as_deref().unwrap_or(c"(null)")),
        nx,
        px,
        py
    ));
    if let Some(line) = tty_clamp_line(ctx, px, py, nx) {
        let ranges = tty_visible_ranges(ctx, line.x, line.y, line.width);
        for range in ranges.storage.iter().take(ranges.used as usize) {
            if range.nx != 0 {
                tty_clear_line(
                    owner,
                    &ctx.style_ctx.defaults,
                    line.y,
                    range.px,
                    range.nx,
                    bg,
                );
            }
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
struct tty_clamped_area {
    x: u_int,
    y: u_int,
    width: u_int,
    height: u_int,
}

fn tty_clamp_area(
    ctx: &tty_ctx,
    px: u_int,
    py: u_int,
    nx: u_int,
    ny: u_int,
) -> Option<tty_clamped_area> {
    let xoff = (ctx.rxoff as u_int).wrapping_add(px);
    let yoff = (ctx.ryoff as u_int).wrapping_add(py);
    if tty_is_visible(ctx, px, py, nx, ny) == 0 {
        return None;
    }
    let (x, width) = if xoff >= ctx.wox && xoff.wrapping_add(nx) <= ctx.wox.wrapping_add(ctx.wsx) {
        (
            (ctx.xoff as u_int).wrapping_add(px).wrapping_sub(ctx.wox),
            nx,
        )
    } else if xoff < ctx.wox && xoff.wrapping_add(nx) > ctx.wox.wrapping_add(ctx.wsx) {
        (0, ctx.wsx)
    } else if xoff < ctx.wox {
        let skip = ctx.wox.wrapping_sub((ctx.xoff as u_int).wrapping_add(px));
        (0, nx.wrapping_sub(skip))
    } else {
        let x = (ctx.xoff as u_int).wrapping_add(px).wrapping_sub(ctx.wox);
        (x, ctx.wsx.wrapping_sub(x))
    };
    if width > nx {
        fatalx(|out| write!(out, "tty_clamp_area: x too big, {} > {}", width, nx));
    }
    let status = (ctx.yoff - ctx.ryoff) as u_int;
    let (y, height) = if yoff >= ctx.woy && yoff.wrapping_add(ny) <= ctx.woy.wrapping_add(ctx.wsy) {
        (
            (ctx.yoff as u_int).wrapping_add(py).wrapping_sub(ctx.woy),
            ny,
        )
    } else if yoff < ctx.woy && yoff.wrapping_add(ny) > ctx.woy.wrapping_add(ctx.wsy) {
        (status, ctx.wsy)
    } else if yoff < ctx.woy {
        let skip = ctx.woy.wrapping_sub(yoff);
        (status, ny.wrapping_sub(skip))
    } else {
        let y = (ctx.yoff as u_int).wrapping_add(py).wrapping_sub(ctx.woy);
        (y, ctx.woy.wrapping_add(ctx.wsy).wrapping_sub(yoff))
    };
    if height > ny {
        fatalx(|out| write!(out, "tty_clamp_area: y too big, {} > {}", height, ny));
    }
    Some(tty_clamped_area {
        x,
        y,
        width,
        height,
    })
}
fn tty_clear_area(
    owner: &ClientRef,
    ctx: &tty_ctx,
    py: u_int,
    ny: u_int,
    px: u_int,
    nx: u_int,
    bg: u_int,
) {
    let name = owner.name();
    log_debug(format_args!(
        "tty_clear_area: {}, {},{} at {},{}",
        log_cstr(name.as_deref().unwrap_or(c"(null)")),
        nx,
        ny,
        px,
        py
    ));
    if nx == 0 || ny == 0 {
        return;
    }
    let defaults = &ctx.style_ctx.defaults;
    let complete = (|tty: &ClientRef| {
        if !tty.clips_terminal_output() && tty_fake_bce(&tty.borrow_terminal(), defaults, bg) == 0 {
            if px == 0 as u_int
                && px.wrapping_add(nx) >= terminal_value!(tty, sx)
                && py.wrapping_add(ny) >= terminal_value!(tty, sy)
                && tty_term_has(&terminal_term(tty), TTYC_ED) != 0
            {
                tty_cursor(tty, 0 as u_int, py);
                tty_putcode(tty, TTYC_ED);
                return true;
            }
            if terminal_term(tty).flags & TERM_DECFRA != 0
                && !(bg == 8 as u_int || bg == 9 as u_int)
            {
                let sequence = format_message_with(|out| {
                    write!(
                        out,
                        "\x1B[32;{};{};{};{}$x",
                        { py.wrapping_add(1 as u_int) },
                        { px.wrapping_add(1 as u_int) },
                        { py.wrapping_add(ny) },
                        { px.wrapping_add(nx) }
                    )
                });
                tty_puts(tty, &sequence);
                return true;
            }
            if px == 0 as u_int
                && px.wrapping_add(nx) >= terminal_value!(tty, sx)
                && ny > 2 as u_int
                && tty_term_has(&terminal_term(tty), TTYC_CSR) != 0
                && tty_term_has(&terminal_term(tty), TTYC_INDN) != 0
            {
                tty_region(tty, py, py.wrapping_add(ny).wrapping_sub(1 as u_int));
                tty_margin_off(tty);
                tty_putcode_i(tty, TTYC_INDN, ny as ::core::ffi::c_int);
                return true;
            }
            if nx > 2 as u_int
                && ny > 2 as u_int
                && tty_term_has(&terminal_term(tty), TTYC_CSR) != 0
                && terminal_term(tty).flags & TERM_DECSLRM != 0
                && tty_term_has(&terminal_term(tty), TTYC_INDN) != 0
            {
                tty_region(tty, py, py.wrapping_add(ny).wrapping_sub(1 as u_int));
                tty_margin(tty, px, px.wrapping_add(nx).wrapping_sub(1 as u_int));
                tty_putcode_i(tty, TTYC_INDN, ny as ::core::ffi::c_int);
                return true;
            }
        }

        false
    })(owner);
    if complete {
        return;
    }
    let mut yy = py;
    while yy < py.wrapping_add(ny) {
        let ranges = tty_visible_ranges(ctx, px, yy, nx);
        for range in &ranges.storage[..ranges.used as usize] {
            if range.nx != 0 {
                tty_clear_line(owner, defaults, yy, range.px, range.nx, bg);
            }
        }
        yy = yy.wrapping_add(1);
    }
}
fn tty_clear_pane_area(
    owner: &ClientRef,
    ctx: &tty_ctx,
    mut py: u_int,
    mut ny: u_int,
    mut px: u_int,
    mut nx: u_int,
    mut bg: u_int,
) {
    if let Some(area) = tty_clamp_area(ctx, px, py, nx, ny) {
        tty_clear_area(owner, ctx, area.y, area.height, area.x, area.width, bg);
    }
}
fn tty_draw_pane(owner: &ClientRef, ctx: &tty_ctx, write: &screen_write_ctx, py: u_int) {
    let name = owner.name();
    log_debug(format_args!(
        "tty_draw_pane: {} {}",
        log_cstr(name.as_deref().unwrap_or(c"(null)")),
        py
    ));
    let line = if ctx.flags & TTY_CTX_WINDOW_BIGGER == 0 {
        tty_clamped_line {
            skip: 0,
            x: ctx.xoff as u_int,
            y: (ctx.yoff as u_int).wrapping_add(py),
            width: ctx.sx,
        }
    } else {
        let Some(line) = tty_clamp_line(ctx, 0, py, ctx.sx) else {
            return;
        };
        line
    };
    let ranges = tty_visible_ranges(ctx, line.x, line.y, line.width);
    {
        let terminal = owner;

        for range in ranges.storage.iter().take(ranges.used as usize) {
            if range.nx != 0 {
                write.with_screen(|s| {
                    tty_draw_line(
                        terminal,
                        s,
                        line.skip.wrapping_add(range.px).wrapping_sub(line.x),
                        py,
                        range.nx,
                        range.px,
                        line.y,
                        Some(&ctx.style_ctx),
                    )
                });
            }
        }
    };
}
fn tty_cmd_redrawline(owner: &ClientRef, ctx: &tty_ctx, write: &screen_write_ctx) {
    if let Some(line) = tty_clamp_line(ctx, ctx.ocx, ctx.ocy, ctx.data.count()) {
        let ranges = tty_visible_ranges(ctx, line.x, line.y, line.width);
        {
            let terminal = owner;

            for range in ranges.storage.iter().take(ranges.used as usize) {
                if range.nx != 0 {
                    write.with_screen(|s| {
                        tty_draw_line(
                            terminal,
                            s,
                            ctx.ocx
                                .wrapping_add(line.skip)
                                .wrapping_add(range.px)
                                .wrapping_sub(line.x),
                            ctx.ocy,
                            range.nx,
                            range.px,
                            line.y,
                            Some(&ctx.style_ctx),
                        )
                    });
                }
            }
        };
    }
}
pub(super) fn tty_check_codeset(utf8: bool, gc: &grid_cell) -> grid_cell {
    if gc.data.size as ::core::ffi::c_int == 1 as ::core::ffi::c_int
        && (gc.data.data[0] as ::core::ffi::c_int) < 0x7f as ::core::ffi::c_int
    {
        return *gc;
    }
    if gc.flags as ::core::ffi::c_int & GRID_FLAG_TAB != 0 {
        return *gc;
    }

    if utf8 {
        return *gc;
    }
    let mut new = *gc;
    if let Some(ch) = CStr::from_bytes_until_nul(&gc.data.data)
        .ok()
        .and_then(|text| tty_acs_reverse_get(text, gc.data.size as usize))
    {
        utf8_set(&mut new.data, ch);
        new.attr = (new.attr as ::core::ffi::c_int | GRID_ATTR_CHARSET) as u_short;
        return new;
    }
    new.data.size = gc.data.width;
    if new.data.size as ::core::ffi::c_int > UTF8_SIZE {
        new.data.size = UTF8_SIZE as u_char;
    }
    new.data.data[..new.data.size as usize].fill(b'_');
    new
}
fn tty_visible_ranges(ctx: &tty_ctx, px: u_int, py: u_int, nx: u_int) -> visible_ranges {
    let mut ranges = visible_ranges::default();
    let Some(pane) = ctx.pane.upgrade() else {
        ranges.ensure(1);
        ranges.storage[0] = visible_range { px, nx };
        ranges.used = 1;
        return ranges;
    };
    let x = px as i32 + ctx.wox as i32;
    let y = py as i32 + ctx.woy as i32 - (ctx.yoff - ctx.ryoff);
    let mut visible = Vec::new();
    crate::window_visible::window_visible_ranges(Some(&pane), x, y, nx, &mut visible);
    ranges.ensure(visible.len() as u32);
    for (index, range) in visible.into_iter().enumerate() {
        ranges.storage[index] = visible_range {
            px: range.px - ctx.wox,
            nx: range.nx,
        };
        ranges.used += 1;
    }
    ranges
}

fn tty_client_ready(ctx: &tty_ctx, owner: &ClientRef) -> bool {
    if owner.attached_session().upgrade().is_none() {
        return false;
    }
    let flags = owner.flags();
    let terminal = owner.borrow_terminal();
    if terminal.term.is_none() || flags & CLIENT_SUSPENDED as u64 != 0 {
        return false;
    }
    ctx.flags & TTY_CTX_INVISIBLE_PANES != 0
        || (flags & CLIENT_REDRAWWINDOW as u64 == 0 && terminal.flags & TTY_FREEZE == 0)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ImageProtocol {
    Sixel,
    Kitty,
}

pub fn tty_has_kitty(owner: &ClientRef) -> bool {
    owner.borrow_terminal().flags & TTY_HAVEKITTY != 0
}

pub fn tty_has_placed_kitty(owner: &ClientRef, outer_id: u32) -> bool {
    owner.borrow_terminal().placed_kitty_ids.contains(&outer_id)
}

fn parse_kitty_tracking_event(bytes: &[u8]) -> Option<(u8, u32)> {
    let body = bytes.strip_prefix(b"\x1B_G")?.strip_suffix(b"\x1B\\")?;
    let kv = match body.iter().position(|&b| b == b';') {
        Some(pos) => &body[..pos],
        None => body,
    };
    let kv_str = std::str::from_utf8(kv).ok()?;
    let mut action = None;
    let mut id = None;
    let mut has_placement = false;
    for pair in kv_str.split(',') {
        if let Some((k, v)) = pair.split_once('=') {
            match k {
                "a" => action = v.as_bytes().first().copied(),
                "i" => id = v.parse::<u32>().ok(),
                "p" if v != "0" => has_placement = true,
                _ => {}
            }
        }
    }
    let act = action?;
    if act == b'd' && has_placement {
        return None;
    }
    Some((act, id?))
}

pub fn tty_sync_kitty_images(owner: &ClientRef, visible_ids: &std::collections::BTreeSet<u32>) {
    if terminal_value!(owner, flags) & TTY_HAVEKITTY == 0
        || terminal_value!(owner, flags) & TTY_STARTED == 0
    {
        return;
    }
    let stale: Vec<u32> = owner
        .borrow_terminal()
        .placed_kitty_ids
        .iter()
        .copied()
        .filter(|id| !visible_ids.contains(id))
        .collect();
    for id in stale {
        let seq = format!("\x1B_Ga=d,d=I,i={id},q=2\x1B\\");
        tty_emit_image(owner, ImageProtocol::Kitty, None, seq.as_bytes());
    }
}

pub fn tty_emit_image(
    owner: &ClientRef,
    protocol: ImageProtocol,
    pos: Option<(u_int, u_int)>,
    bytes: &[u8],
) {
    let supported = match protocol {
        ImageProtocol::Sixel => terminal_term(owner).flags & TERM_SIXEL != 0,
        ImageProtocol::Kitty => terminal_value!(owner, flags) & TTY_HAVEKITTY != 0,
    };
    if !supported || terminal_value!(owner, flags) & TTY_STARTED == 0 {
        return;
    }
    if protocol == ImageProtocol::Kitty {
        let trackable = bytes.len() >= 6
            && &bytes[..5] == b"\x1B_Ga="
            && matches!(bytes[5], b'p' | b'T' | b'd');
        if trackable {
            if let Some((action, id)) = parse_kitty_tracking_event(bytes) {
                let mut terminal = owner.borrow_terminal_mut();
                match action {
                    b'p' | b'T' => {
                        terminal.placed_kitty_ids.insert(id);
                    }
                    b'd' => {
                        terminal.placed_kitty_ids.remove(&id);
                    }
                    _ => {}
                }
            }
        }
    }
    terminal_set!(owner, flags, |=, TTY_NOBLOCK);
    if let Some((x, y)) = pos {
        use std::io::Write as _;
        let mut cup_buf = [0u8; 32];
        let mut cur = std::io::Cursor::new(&mut cup_buf[..]);
        let _ = write!(cur, "\x1B[{};{}H", y + 1, x + 1);
        let len = cur.position() as usize;
        tty_add(owner, &cup_buf[..len]);
    }
    tty_add(owner, bytes);
    if protocol != ImageProtocol::Kitty || pos.is_some() {
        tty_invalidate(owner);
    }
}

/// A screen update replayed on every client showing that screen.
#[derive(Clone, Copy)]
pub enum TtyCmd<'a> {
    SyncStart,
    AlignmentTest,
    ClearCharacter,
    ClearEndOfScreen,
    ClearStartOfScreen,
    ClearScreen,
    SetSelection,
    RawString,
    Image(ImageProtocol, Option<(u_int, u_int)>),
    InsertCharacter(&'a screen_write_ctx<'a>),
    DeleteCharacter(&'a screen_write_ctx<'a>),
    InsertLine(&'a screen_write_ctx<'a>),
    DeleteLine(&'a screen_write_ctx<'a>),
    ReverseIndex(&'a screen_write_ctx<'a>),
    ScrollUp(&'a screen_write_ctx<'a>),
    ScrollDown(&'a screen_write_ctx<'a>),
    RedrawLine(&'a screen_write_ctx<'a>),
    Cell(&'a screen_write_ctx<'a>, &'a grid_cell),
    Cells(&'a screen_write_ctx<'a>, &'a grid_cell),
}

fn tty_cmd(owner: &ClientRef, ctx: &tty_ctx, cmd: TtyCmd<'_>) {
    match cmd {
        TtyCmd::SyncStart => tty_cmd_syncstart(owner, ctx),
        TtyCmd::AlignmentTest => tty_cmd_alignmenttest(owner, ctx),
        TtyCmd::ClearCharacter => tty_cmd_clearcharacter(owner, ctx),
        TtyCmd::ClearEndOfScreen => tty_cmd_clearendofscreen(owner, ctx),
        TtyCmd::ClearStartOfScreen => tty_cmd_clearstartofscreen(owner, ctx),
        TtyCmd::ClearScreen => tty_cmd_clearscreen(owner, ctx),
        TtyCmd::SetSelection => tty_cmd_setselection(owner, ctx),
        TtyCmd::RawString => tty_cmd_rawstring(owner, ctx),
        TtyCmd::Image(protocol, pos) => tty_cmd_image(owner, ctx, protocol, pos),
        TtyCmd::InsertCharacter(s) => tty_cmd_insertcharacter(owner, ctx, s),
        TtyCmd::DeleteCharacter(s) => tty_cmd_deletecharacter(owner, ctx, s),
        TtyCmd::InsertLine(s) => tty_cmd_insertline(owner, ctx, s),
        TtyCmd::DeleteLine(s) => tty_cmd_deleteline(owner, ctx, s),
        TtyCmd::ReverseIndex(s) => tty_cmd_reverseindex(owner, ctx, s),
        TtyCmd::ScrollUp(s) => tty_cmd_scrollup(owner, ctx, s),
        TtyCmd::ScrollDown(s) => tty_cmd_scrolldown(owner, ctx, s),
        TtyCmd::RedrawLine(s) => tty_cmd_redrawline(owner, ctx, s),
        TtyCmd::Cell(s, gc) => tty_cmd_cell(owner, ctx, s, gc),
        TtyCmd::Cells(s, gc) => tty_cmd_cells(owner, ctx, s, gc),
    }
}

pub fn tty_write(cmd: TtyCmd<'_>, ctx: &mut tty_ctx) {
    let Some(mut set_client_cb) = ctx.set_client_cb.take() else {
        return;
    };
    let mut cursor = ClientRegistry::first();
    while let Some(owner) = cursor {
        if tty_client_ready(ctx, &owner) {
            let state = set_client_cb(ctx, &owner);
            if state == -1 {
                break;
            }
            if state != 0 {
                tty_cmd(&owner, ctx, cmd);
            }
        }
        cursor = ClientRegistry::next(&owner);
    }
    if ctx.set_client_cb.is_none() {
        ctx.set_client_cb = Some(set_client_cb);
    }
}

fn tty_cmd_insertcharacter(owner: &ClientRef, ctx: &tty_ctx, write: &screen_write_ctx) {
    let complete = (|tty: &ClientRef| {
        if ctx.flags & TTY_CTX_WINDOW_BIGGER != 0
            || !(ctx.xoff == 0 as ::core::ffi::c_int && ctx.sx >= terminal_value!(tty, sx))
            || tty_fake_bce(&tty.borrow_terminal(), &ctx.style_ctx.defaults, ctx.bg) != 0
            || tty_term_has(&terminal_term(tty), TTYC_ICH) == 0
                && tty_term_has(&terminal_term(tty), TTYC_ICH1) == 0
            || tty.clips_terminal_output()
        {
            return false;
        }
        tty_default_attributes(tty, ctx.bg, Some(&ctx.style_ctx));
        tty_cursor_pane(tty, ctx, ctx.ocx, ctx.ocy);
        tty_emulate_repeat(tty, TTYC_ICH, TTYC_ICH1, ctx.data.count());

        true
    })(owner);
    if !complete {
        tty_draw_pane(owner, ctx, write, ctx.ocy);
    }
}
fn tty_cmd_deletecharacter(owner: &ClientRef, ctx: &tty_ctx, write: &screen_write_ctx) {
    let complete = (|tty: &ClientRef| {
        if ctx.flags & TTY_CTX_WINDOW_BIGGER != 0
            || !(ctx.xoff == 0 as ::core::ffi::c_int && ctx.sx >= terminal_value!(tty, sx))
            || tty_fake_bce(&tty.borrow_terminal(), &ctx.style_ctx.defaults, ctx.bg) != 0
            || tty_term_has(&terminal_term(tty), TTYC_DCH) == 0
                && tty_term_has(&terminal_term(tty), TTYC_DCH1) == 0
            || tty.clips_terminal_output()
        {
            return false;
        }
        tty_default_attributes(tty, ctx.bg, Some(&ctx.style_ctx));
        tty_cursor_pane(tty, ctx, ctx.ocx, ctx.ocy);
        tty_emulate_repeat(tty, TTYC_DCH, TTYC_DCH1, ctx.data.count());

        true
    })(owner);
    if !complete {
        tty_draw_pane(owner, ctx, write, ctx.ocy);
    }
}
fn tty_cmd_clearcharacter(owner: &ClientRef, ctx: &tty_ctx) {
    {
        let tty = owner;

        tty_default_attributes(tty, ctx.bg, Some(&ctx.style_ctx));
    };
    tty_clear_pane_line(owner, ctx, ctx.ocy, ctx.ocx, ctx.data.count(), ctx.bg);
}
fn tty_cmd_insertline(owner: &ClientRef, ctx: &tty_ctx, write: &screen_write_ctx) {
    let complete = (|tty: &ClientRef| {
        if ctx.flags & TTY_CTX_WINDOW_BIGGER != 0
            || !(ctx.xoff == 0 as ::core::ffi::c_int && ctx.sx >= terminal_value!(tty, sx))
            || tty_fake_bce(&tty.borrow_terminal(), &ctx.style_ctx.defaults, ctx.bg) != 0
            || tty_term_has(&terminal_term(tty), TTYC_CSR) == 0
            || tty_term_has(&terminal_term(tty), TTYC_IL1) == 0
            || ctx.sx == 1 as u_int
            || ctx.sy == 1 as u_int
            || tty.clips_terminal_output()
        {
            return false;
        }
        tty_default_attributes(tty, ctx.bg, Some(&ctx.style_ctx));
        tty_region_pane(tty, ctx, ctx.orupper, ctx.orlower);
        tty_margin_off(tty);
        tty_cursor_pane(tty, ctx, ctx.ocx, ctx.ocy);
        tty_emulate_repeat(tty, TTYC_IL, TTYC_IL1, ctx.data.count());
        terminal_set!(tty, cy, =, UINT_MAX as u_int);
        terminal_set!(tty, cx, =, terminal_value!(tty, cy));

        true
    })(owner);
    if !complete {
        tty_redraw_region(owner, ctx, write);
    }
}
fn tty_cmd_deleteline(owner: &ClientRef, ctx: &tty_ctx, write: &screen_write_ctx) {
    let complete = (|tty: &ClientRef| {
        if ctx.flags & TTY_CTX_WINDOW_BIGGER != 0
            || !(ctx.xoff == 0 as ::core::ffi::c_int && ctx.sx >= terminal_value!(tty, sx))
            || tty_fake_bce(&tty.borrow_terminal(), &ctx.style_ctx.defaults, ctx.bg) != 0
            || tty_term_has(&terminal_term(tty), TTYC_CSR) == 0
            || tty_term_has(&terminal_term(tty), TTYC_DL1) == 0
            || ctx.sx == 1 as u_int
            || ctx.sy == 1 as u_int
            || tty.clips_terminal_output()
        {
            return false;
        }
        tty_default_attributes(tty, ctx.bg, Some(&ctx.style_ctx));
        tty_region_pane(tty, ctx, ctx.orupper, ctx.orlower);
        tty_margin_off(tty);
        tty_cursor_pane(tty, ctx, ctx.ocx, ctx.ocy);
        tty_emulate_repeat(tty, TTYC_DL, TTYC_DL1, ctx.data.count());
        terminal_set!(tty, cy, =, UINT_MAX as u_int);
        terminal_set!(tty, cx, =, terminal_value!(tty, cy));

        true
    })(owner);
    if !complete {
        tty_redraw_region(owner, ctx, write);
    }
}
fn tty_cmd_reverseindex(owner: &ClientRef, ctx: &tty_ctx, write: &screen_write_ctx) {
    let complete = (|tty: &ClientRef| {
        if ctx.ocy != ctx.orupper {
            return true;
        }
        if ctx.flags & TTY_CTX_WINDOW_BIGGER != 0
            || !(ctx.xoff == 0 as ::core::ffi::c_int && ctx.sx >= terminal_value!(tty, sx))
                && terminal_term(tty).flags & TERM_DECSLRM == 0
            || tty_fake_bce(&tty.borrow_terminal(), &ctx.style_ctx.defaults, 8 as u_int) != 0
            || tty_term_has(&terminal_term(tty), TTYC_CSR) == 0
            || tty_term_has(&terminal_term(tty), TTYC_RI) == 0
                && tty_term_has(&terminal_term(tty), TTYC_RIN) == 0
            || ctx.sx == 1 as u_int
            || ctx.sy == 1 as u_int
            || tty.clips_terminal_output()
        {
            return false;
        }
        tty_default_attributes(tty, ctx.bg, Some(&ctx.style_ctx));
        tty_region_pane(tty, ctx, ctx.orupper, ctx.orlower);
        tty_margin_pane(tty, ctx);
        tty_cursor_pane(tty, ctx, ctx.ocx, ctx.orupper);
        if tty_term_has(&terminal_term(tty), TTYC_RI) != 0 {
            tty_putcode(tty, TTYC_RI);
        } else {
            tty_putcode_i(tty, TTYC_RIN, 1 as ::core::ffi::c_int);
        };

        true
    })(owner);
    if !complete {
        tty_redraw_region(owner, ctx, write);
    }
}
fn tty_cmd_scrollup(owner: &ClientRef, ctx: &tty_ctx, write: &screen_write_ctx) {
    let complete = (|tty: &ClientRef| {
        let mut i: u_int = 0;
        if ctx.flags & TTY_CTX_WINDOW_BIGGER != 0
            || !(ctx.xoff == 0 as ::core::ffi::c_int && ctx.sx >= terminal_value!(tty, sx))
                && terminal_term(tty).flags & TERM_DECSLRM == 0
            || tty_fake_bce(&tty.borrow_terminal(), &ctx.style_ctx.defaults, 8 as u_int) != 0
            || tty_term_has(&terminal_term(tty), TTYC_CSR) == 0
            || ctx.sx == 1 as u_int
            || ctx.sy == 1 as u_int
            || tty.clips_terminal_output()
        {
            return false;
        }
        tty_default_attributes(tty, ctx.bg, Some(&ctx.style_ctx));
        tty_region_pane(tty, ctx, ctx.orupper, ctx.orlower);
        tty_margin_pane(tty, ctx);
        if ctx.data.count() == 1 as u_int || tty_term_has(&terminal_term(tty), TTYC_INDN) == 0 {
            if terminal_term(tty).flags & TERM_DECSLRM == 0 {
                tty_cursor(tty, 0 as u_int, terminal_value!(tty, rlower));
            } else {
                tty_cursor(
                    tty,
                    terminal_value!(tty, rright),
                    terminal_value!(tty, rlower),
                );
            }
            i = 0 as u_int;
            while i < ctx.data.count() {
                tty_putc(tty, '\n' as i32 as u_char);
                i = i.wrapping_add(1);
            }
        } else {
            if terminal_value!(tty, cy) == UINT_MAX {
                tty_cursor(tty, 0 as u_int, 0 as u_int);
            } else {
                tty_cursor(tty, 0 as u_int, terminal_value!(tty, cy));
            }
            tty_putcode_i(tty, TTYC_INDN, ctx.data.count() as ::core::ffi::c_int);
        };

        true
    })(owner);
    if !complete {
        tty_redraw_region(owner, ctx, write);
    }
}
fn tty_cmd_scrolldown(owner: &ClientRef, ctx: &tty_ctx, write: &screen_write_ctx) {
    let complete = (|tty: &ClientRef| {
        let mut i: u_int = 0;
        if ctx.flags & TTY_CTX_WINDOW_BIGGER != 0
            || !(ctx.xoff == 0 as ::core::ffi::c_int && ctx.sx >= terminal_value!(tty, sx))
                && terminal_term(tty).flags & TERM_DECSLRM == 0
            || tty_fake_bce(&tty.borrow_terminal(), &ctx.style_ctx.defaults, 8 as u_int) != 0
            || tty_term_has(&terminal_term(tty), TTYC_CSR) == 0
            || tty_term_has(&terminal_term(tty), TTYC_RI) == 0
                && tty_term_has(&terminal_term(tty), TTYC_RIN) == 0
            || ctx.sx == 1 as u_int
            || ctx.sy == 1 as u_int
            || tty.clips_terminal_output()
        {
            return false;
        }
        tty_default_attributes(tty, ctx.bg, Some(&ctx.style_ctx));
        tty_region_pane(tty, ctx, ctx.orupper, ctx.orlower);
        tty_margin_pane(tty, ctx);
        tty_cursor_pane(tty, ctx, ctx.ocx, ctx.orupper);
        if tty_term_has(&terminal_term(tty), TTYC_RIN) != 0 {
            tty_putcode_i(tty, TTYC_RIN, ctx.data.count() as ::core::ffi::c_int);
        } else {
            i = 0 as u_int;
            while i < ctx.data.count() {
                tty_putcode(tty, TTYC_RI);
                i = i.wrapping_add(1);
            }
        };

        true
    })(owner);
    if !complete {
        tty_redraw_region(owner, ctx, write);
    }
}
fn tty_cmd_clearendofscreen(owner: &ClientRef, ctx: &tty_ctx) {
    let mut px: u_int = 0;
    let mut py: u_int = 0;
    let mut nx: u_int = 0;
    let mut ny: u_int = 0;
    {
        let tty = owner;

        tty_default_attributes(tty, ctx.bg, Some(&ctx.style_ctx));
        tty_region_pane(tty, ctx, 0 as u_int, ctx.sy.wrapping_sub(1 as u_int));
        tty_margin_off(tty);
    };
    px = 0 as u_int;
    nx = ctx.sx;
    py = ctx.ocy.wrapping_add(1 as u_int);
    ny = ctx.sy.wrapping_sub(ctx.ocy).wrapping_sub(1 as u_int);
    tty_clear_pane_area(owner, ctx, py, ny, px, nx, ctx.bg);
    px = ctx.ocx;
    nx = ctx.sx.wrapping_sub(ctx.ocx);
    py = ctx.ocy;
    tty_clear_pane_line(owner, ctx, py, px, nx, ctx.bg);
}
fn tty_cmd_clearstartofscreen(owner: &ClientRef, ctx: &tty_ctx) {
    let mut px: u_int = 0;
    let mut py: u_int = 0;
    let mut nx: u_int = 0;
    let mut ny: u_int = 0;
    {
        let tty = owner;

        tty_default_attributes(tty, ctx.bg, Some(&ctx.style_ctx));
        tty_region_pane(tty, ctx, 0 as u_int, ctx.sy.wrapping_sub(1 as u_int));
        tty_margin_off(tty);
    };
    px = 0 as u_int;
    nx = ctx.sx;
    py = 0 as u_int;
    ny = ctx.ocy;
    tty_clear_pane_area(owner, ctx, py, ny, px, nx, ctx.bg);
    px = 0 as u_int;
    nx = ctx.ocx.wrapping_add(1 as u_int);
    py = ctx.ocy;
    tty_clear_pane_line(owner, ctx, py, px, nx, ctx.bg);
}
fn tty_cmd_clearscreen(owner: &ClientRef, ctx: &tty_ctx) {
    let mut px: u_int = 0;
    let mut py: u_int = 0;
    let mut nx: u_int = 0;
    let mut ny: u_int = 0;
    {
        let tty = owner;

        tty_default_attributes(tty, ctx.bg, Some(&ctx.style_ctx));
        tty_region_pane(tty, ctx, 0 as u_int, ctx.sy.wrapping_sub(1 as u_int));
        tty_margin_off(tty);
    };
    px = 0 as u_int;
    nx = ctx.sx;
    py = 0 as u_int;
    ny = ctx.sy;
    tty_clear_pane_area(owner, ctx, py, ny, px, nx, ctx.bg);
}
fn tty_cmd_alignmenttest(owner: &ClientRef, ctx: &tty_ctx) {
    let complete = (|tty: &ClientRef| {
        let mut i: u_int = 0;
        let mut j: u_int = 0;
        if ctx.flags & TTY_CTX_WINDOW_BIGGER != 0 || tty.clips_terminal_output() {
            return false;
        }
        tty_attributes(tty, &grid_default_cell, Some(&ctx.style_ctx));
        tty_region_pane(tty, ctx, 0 as u_int, ctx.sy.wrapping_sub(1 as u_int));
        tty_margin_off(tty);
        j = 0 as u_int;
        while j < ctx.sy {
            tty_cursor_pane(tty, ctx, 0 as u_int, j);
            i = 0 as u_int;
            while i < ctx.sx {
                tty_putc(tty, 'E' as i32 as u_char);
                i = i.wrapping_add(1);
            }
            j = j.wrapping_add(1);
        }

        true
    })(owner);
    if !complete {
        ctx.redraw_cb.as_ref().expect("non-null redraw callback")(ctx);
    }
}
fn tty_cmd_cell(owner: &ClientRef, ctx: &tty_ctx, write: &screen_write_ctx, gc: &grid_cell) {
    let px = (ctx.xoff as u_int)
        .wrapping_add(ctx.ocx)
        .wrapping_sub(ctx.wox);
    let py = (ctx.yoff as u_int)
        .wrapping_add(ctx.ocy)
        .wrapping_sub(ctx.woy);
    if tty_is_visible(ctx, ctx.ocx, ctx.ocy, 1, 1) == 0 {
        return;
    }
    if gc.data.width == 1 && tty_visible_ranges(ctx, px, py, 1).is_empty() {
        return;
    }
    if gc.data.width > 1 {
        let ranges = tty_visible_ranges(ctx, px, py, gc.data.width as u_int);
        let visible = ranges
            .storage
            .iter()
            .take(ranges.used as usize)
            .fold(0_u32, |total, range| total.wrapping_add(range.nx));
        if visible < gc.data.width as u_int {
            {
                let terminal = owner;

                write.with_screen(|s| {
                    tty_draw_line(
                        terminal,
                        s,
                        s.cx,
                        s.cy,
                        gc.data.width as u_int,
                        px,
                        py,
                        Some(&ctx.style_ctx),
                    )
                });
            };
            return;
        }
    }
    {
        let terminal = owner;

        if px > terminal_value!(terminal, sx).wrapping_sub(1)
            && ctx.ocy == ctx.orlower
            && ctx.xoff == 0
            && ctx.sx >= terminal_value!(terminal, sx)
        {
            tty_region_pane(terminal, ctx, ctx.orupper, ctx.orlower);
        }
        tty_margin_off(terminal);
        if ctx.flags & TTY_CTX_CELL_INVALIDATE != 0 {
            tty_invalidate(terminal);
        }
        tty_cursor_pane_unless_wrap(terminal, ctx, ctx.ocx, ctx.ocy);
    };
    tty_cell(owner, gc, Some(&ctx.style_ctx));
    if ctx.flags & TTY_CTX_CELL_INVALIDATE != 0 {
        tty_invalidate(owner);
    }
}

fn tty_cmd_cells(owner: &ClientRef, ctx: &tty_ctx, write: &screen_write_ctx, gc: &grid_cell) {
    let data = ctx.data.bytes();
    let n = data.len();
    if tty_is_visible(ctx, ctx.ocx, ctx.ocy, n as u_int, 1) == 0 {
        return;
    }
    if ctx.flags & TTY_CTX_WINDOW_BIGGER != 0
        && ((ctx.xoff as u_int).wrapping_add(ctx.ocx) < ctx.wox
            || ((ctx.xoff as u_int).wrapping_add(ctx.ocx) as size_t).wrapping_add(n)
                > ctx.wox.wrapping_add(ctx.wsx) as size_t)
    {
        let draw_line = {
            let tty = owner.borrow_terminal();
            ctx.flags & TTY_CTX_WRAPPED == 0
                || !(ctx.xoff == 0 && ctx.sx >= tty.sx)
                || tty
                    .term
                    .as_ref()
                    .is_some_and(|term| term.flags & TERM_NOAM != 0)
                || (ctx.xoff as u_int).wrapping_add(ctx.ocx) != 0
                || (ctx.yoff as u_int).wrapping_add(ctx.ocy) != tty.cy.wrapping_add(1)
                || tty.cx < tty.sx
                || tty.cy == tty.rlower
        };
        if draw_line {
            tty_draw_pane(owner, ctx, write, ctx.ocy);
        } else {
            ctx.redraw_cb.as_ref().expect("non-null redraw callback")(ctx);
        }
        return;
    }
    {
        let terminal = owner;

        tty_margin_off(terminal);
        tty_cursor_pane_unless_wrap(terminal, ctx, ctx.ocx, ctx.ocy);
        tty_attributes(terminal, gc, Some(&ctx.style_ctx));
    };
    let px = (ctx.xoff as u_int)
        .wrapping_add(ctx.ocx)
        .wrapping_sub(ctx.wox);
    let py = (ctx.yoff as u_int)
        .wrapping_add(ctx.ocy)
        .wrapping_sub(ctx.woy);
    let ranges = tty_visible_ranges(ctx, px, py, n as u_int);
    {
        let terminal = owner;

        for range in ranges.storage.iter().take(ranges.used as usize) {
            if range.nx != 0 {
                let cx = range
                    .px
                    .wrapping_sub(ctx.xoff as u_int)
                    .wrapping_add(ctx.wox);
                tty_cursor_pane_unless_wrap(terminal, ctx, cx, ctx.ocy);
                tty_putn(
                    terminal,
                    &data[(range.px - px) as usize..(range.px - px + range.nx) as usize],
                    range.nx,
                );
            }
        }
    };
}

fn tty_cmd_setselection(owner: &ClientRef, ctx: &tty_ctx) {
    let (clip, data) = ctx.data.selection();
    tty_set_selection(owner, clip, data);
}

pub fn tty_set_selection(owner: &ClientRef, clip: &CStr, data: &[u8]) {
    let sequence = {
        let mut terminal = owner.borrow_terminal_mut();
        tty_selection_sequence(&mut terminal, clip, data)
    };
    if let Some(sequence) = sequence.filter(|sequence| !sequence.is_empty()) {
        owner.write_terminal(sequence.to_bytes());
    }
}

fn tty_selection_sequence(
    terminal: &mut tty,
    clip: &CStr,
    data: &[u8],
) -> Option<std::ffi::CString> {
    if terminal.flags & TTY_STARTED == 0 {
        return None;
    }
    let term = tty_term_owner_ptr(&terminal.term).expect("client has a terminal");
    if tty_term_has(term, TTYC_MS) == 0 {
        return None;
    }
    let encoded = std::ffi::CString::new(base64::encode(data)).expect("base64 has no NUL");
    terminal.flags |= TTY_NOBLOCK;
    Some(tty_term_string_ss(term, TTYC_MS, clip, &encoded))
}
fn tty_cmd_rawstring(owner: &ClientRef, ctx: &tty_ctx) {
    {
        let terminal = owner;

        terminal_set!(terminal, flags, |=, TTY_NOBLOCK);
        tty_add(terminal, ctx.data.bytes());
        tty_invalidate(terminal);
    };
}
fn tty_cmd_image(
    owner: &ClientRef,
    ctx: &tty_ctx,
    protocol: ImageProtocol,
    pos: Option<(u_int, u_int)>,
) {
    let screen_pos = match pos {
        Some((px, py)) => {
            let wx = (ctx.xoff as u_int).wrapping_add(px);
            let wy = (ctx.yoff as u_int).wrapping_add(py);
            if wx < ctx.wox || wy < ctx.woy {
                return;
            }
            Some((wx - ctx.wox, wy - ctx.woy))
        }
        None => None,
    };
    tty_emit_image(owner, protocol, screen_pos, ctx.data.bytes());
}
fn tty_cmd_syncstart(owner: &ClientRef, ctx: &tty_ctx) {
    let sync = if ctx.flags & TTY_CTX_OVERLAY_SYNC != 0 {
        ctx.flags & TTY_CTX_SYNC != 0
    } else {
        ctx.flags & TTY_CTX_SYNC != 0 || owner.clips_terminal_output()
    };
    if sync {
        tty_sync_start(owner);
    }
}

pub fn tty_cell(owner: &ClientRef, gc: &grid_cell, style_ctx: Option<&tty_style_ctx>) {
    {
        let terminal = owner.borrow_terminal();
        if terminal
            .term
            .as_ref()
            .is_some_and(|term| term.flags & TERM_NOAM != 0)
            && terminal.cy == terminal.sy.wrapping_sub(1)
            && terminal.cx == terminal.sx.wrapping_sub(1)
        {
            return;
        }
    };
    if gc.flags as i32 & GRID_FLAG_PADDING != 0 {
        return;
    }
    (|terminal: &ClientRef| {
        let converted = tty_check_codeset(terminal.flags() & CLIENT_UTF8 as u64 != 0, gc);
        tty_attributes(terminal, &converted, style_ctx);
        if converted.data.size == 1 {
            let byte = converted.data.data[0];
            if byte < 0x20 || byte == 0x7f {
                return;
            }
            tty_putc(terminal, byte);
        } else if terminal_value!(terminal, flags) & TTY_XTERMJS != 0
            && tty_xtermjs_ambiguous_wide(&converted.data)
        {
            tty_putn_xtermjs_wide(terminal, &converted.data);
        } else {
            tty_putn(
                terminal,
                &converted.data.data[..converted.data.size as usize],
                converted.data.width as u_int,
            );
        }
    })(owner);
}

fn tty_clipboard_query_callback(owner: &ClientRef) {
    owner.borrow_terminal_mut().flags &= !TTY_OSC52QUERY;
}
/// Ask the terminal for its clipboard contents on behalf of a pane.
pub fn tty_request_clipboard(owner: &ClientRef) {
    let query = tty_term_string_ss(&terminal_term(owner), TTYC_MS, c"", c"?");
    if !query.is_empty() {
        owner.write_terminal(query.to_bytes());
    }
}
pub fn tty_clipboard_query(owner: &ClientRef) {
    {
        let tty = owner.borrow_terminal();
        if tty.flags & TTY_STARTED == 0 || tty.flags & TTY_OSC52QUERY != 0 {
            return;
        }
    }
    tty_request_clipboard(owner);
    let timeout = Duration::from_secs(TTY_QUERY_TIMEOUT as u64);
    let mut tty = owner.borrow_terminal_mut();
    tty.flags |= TTY_OSC52QUERY;
    tty.clipboard_timer = Some(
        Timer::new(
            timeout,
            tty_client_timer_callback(owner, tty_clipboard_query_callback),
        )
        .expect("arm timer"),
    );
}

/// Parse a control client's colour report. The client stops waiting for the
/// reported colour, as for a reply from its own terminal.
pub fn tty_parse_colour_report(owner: &ClientRef, report: &[u8]) -> Option<ColourReport> {
    let name = owner.name();
    let mut size: size_t = 0;
    let (status, colour) = super::keys::tty_keys_colours(name.as_deref(), report, &mut size);
    let colour = colour.filter(|_| status == 0)?;
    owner.borrow_terminal_mut().flags &= !colour.wait_flag();
    Some(colour)
}

/// Capability queries; the terminal must be open.
impl tty {
    fn opened_term(&self) -> &tty_term {
        self.term.as_deref().expect("terminal description")
    }
    pub fn has(&self, code: tty_code_code) -> bool {
        tty_term_has(self.opened_term(), code) != 0
    }
    pub fn has_capability_name(&self, name: &CStr) -> bool {
        super::term::tty_term_has_name(self.opened_term(), name) != 0
    }
    pub fn has_feature(&self, name: &CStr, utf8: bool) -> bool {
        super::features::tty_feature_present(self.opened_term(), name, utf8) != 0
    }
    pub fn clipboard_invalid(&self) -> bool {
        self.opened_term().flags & TERM_INVALIDMS != 0
    }
    /// Terminal flags for colour escapes; a closed terminal accepts all colours.
    pub fn colour_flags(&self) -> ::core::ffi::c_int {
        if self.flags & TTY_OPENED != 0 {
            self.term.as_deref().map(|term| term.flags)
        } else {
            None
        }
        .unwrap_or(TERM_256COLOURS | TERM_RGBCOLOURS)
    }
    pub fn colour_count(&self) -> u_int {
        let term = self.opened_term();
        if term.flags & TERM_RGBCOLOURS != 0 {
            16777216
        } else if term.flags & TERM_256COLOURS != 0 {
            256
        } else {
            match tty_term_number(term, TTYC_COLORS) as u32 {
                0..=7 => 2,
                8..=15 => 8,
                _ => 16,
            }
        }
    }
}

#[cfg(test)]
mod clipping_tests {
    use super::{TTY_CTX_WINDOW_BIGGER, tty_clamp_area, tty_clamp_line, tty_ctx, tty_follow_cell};

    #[test]
    fn the_view_rests_on_the_nearest_pane_start_that_shows_the_pane() {
        let stops = [0, 40, 80, 120];
        let follow = |cell, previous| tty_follow_cell(&stops, cell, 80, 200, previous, None);
        assert_eq!(follow((80, 39), 80), 80);
        assert_eq!(follow((80, 39), 40), 40);
        assert_eq!(
            tty_follow_cell(&stops, (80, 39), 80, 200, 80, Some(118)),
            80
        );
        assert_eq!(follow((80, 39), 0), 40);
        assert_eq!(follow((40, 39), 120), 40);
        assert_eq!(follow((40, 39), 25), 40);
        assert_eq!(follow((40, 39), 20), 0);
        assert_eq!(tty_follow_cell(&stops, (120, 39), 120, 200, 0, None), 40);
    }

    #[test]
    fn a_view_shorter_than_the_pane_keeps_the_cursor_in_sight() {
        let follow =
            |previous, cursor| tty_follow_cell(&[0, 40, 121], (40, 80), 40, 201, previous, cursor);
        assert_eq!(follow(0, None), 40);
        assert_eq!(follow(121, None), 80);
        assert_eq!(follow(40, Some(111)), 72);
        assert_eq!(follow(72, Some(51)), 51);
        assert_eq!(follow(51, Some(70)), 51);
        assert_eq!(tty_follow_cell(&[0], (0, 24), 24, 24, 5, Some(23)), 0);
        assert_eq!(tty_follow_cell(&[0], (0, 24), 10, 24, 0, Some(23)), 14);
        assert_eq!(tty_follow_cell(&[0], (0, 24), 10, 24, 14, Some(3)), 3);
    }

    #[test]
    fn clipping_matches_tmux_at_viewport_edges_and_for_empty_regions() {
        let ctx = tty_ctx {
            flags: TTY_CTX_WINDOW_BIGGER,
            xoff: 8,
            yoff: 18,
            rxoff: 8,
            ryoff: 18,
            wox: 10,
            woy: 20,
            wsx: 30,
            wsy: 10,
            ..Default::default()
        };
        for (input, line, area) in [
            ((3, 2, 5, 2), Some((0, 1, 0, 5)), Some((1, 0, 5, 2))),
            ((0, 2, 5, 3), Some((2, 0, 0, 3)), Some((0, 0, 3, 3))),
            ((30, 2, 6, 5), Some((0, 28, 0, 2)), Some((28, 0, 2, 5))),
            ((0, 2, 40, 20), Some((10, 0, 0, 30)), Some((0, 0, 30, 10))),
            ((0, 2, 2, 1), None, None),
            ((32, 2, 2, 1), None, None),
            ((3, 0, 5, 2), None, None),
            ((3, 12, 5, 1), None, None),
            ((3, 3, 0, 0), Some((0, 1, 1, 0)), Some((1, 1, 0, 0))),
            ((0, 0, 5, 5), None, Some((0, 0, 3, 3))),
            ((30, 10, 6, 5), Some((0, 28, 8, 2)), Some((28, 8, 2, 2))),
            ((0, 0, 40, 20), None, Some((0, 0, 30, 10))),
        ] {
            let (px, py, nx, ny) = input;
            assert_eq!(
                tty_clamp_line(&ctx, px, py, nx).map(|r| (r.skip, r.x, r.y, r.width)),
                line,
                "line {input:?}"
            );
            assert_eq!(
                tty_clamp_area(&ctx, px, py, nx, ny).map(|r| (r.x, r.y, r.width, r.height)),
                area,
                "area {input:?}"
            );
        }
    }
}

#[cfg(test)]
mod codeset_tests {
    use super::{GRID_ATTR_CHARSET, GRID_FLAG_TAB, grid_cell, grid_default_cell, tty_check_codeset};

    fn character(text: &str, width: u8) -> grid_cell {
        let mut cell = grid_default_cell;
        cell.data.data = [0; 32];
        cell.data.data[..text.len()].copy_from_slice(text.as_bytes());
        cell.data.size = text.len() as u8;
        cell.data.have = text.len() as u8;
        cell.data.width = width;
        cell.fg = 1;
        cell.bg = 4;
        cell.link = 7;
        cell
    }

    #[test]
    fn codeset_conversion_preserves_cells_and_independent_results() {
        let wide = character("漢", 2);
        let first = tty_check_codeset(false, &wide);
        assert_eq!(&first.data.data[..first.data.size as usize], b"__");
        assert_eq!((first.fg, first.bg, first.link), (1, 4, 7));

        let border = character("─", 1);
        let second = tty_check_codeset(false, &border);
        assert_eq!(&second.data.data[..second.data.size as usize], b"q");
        assert_ne!(second.attr as i32 & GRID_ATTR_CHARSET, 0);
        assert_eq!(&first.data.data[..first.data.size as usize], b"__");
        assert_eq!(&wide.data.data[..wide.data.size as usize], "漢".as_bytes());

        let utf8 = tty_check_codeset(true, &wide);
        assert_eq!(&utf8.data.data[..utf8.data.size as usize], "漢".as_bytes());
        let mut tab = wide;
        tab.flags = GRID_FLAG_TAB as u8;
        let tab = tty_check_codeset(false, &tab);
        assert_eq!(tab.data.size, wide.data.size);
        assert_eq!(tab.data.data, wide.data.data);
        let ascii = tty_check_codeset(false, &character("A", 1));
        assert_eq!(&ascii.data.data[..ascii.data.size as usize], b"A");
    }
}
