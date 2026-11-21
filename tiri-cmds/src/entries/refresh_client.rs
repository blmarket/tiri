use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use tiri_core::arguments::{
    args_count, args_flag_values, args_get, args_has, args_parse, args_string,
};
use tiri_core::compat::strtonum::strtonum;
use tiri_core::control::{
    control_add_sub, control_clear_window_size, control_continue_pane, control_pause_pane,
    control_remove_sub, control_set_pane_off, control_set_pane_on, control_set_window_size,
};
use tiri_core::format::bytes::{cstr_suffix, write_cstr};
use tiri_core::log::{log_cstr, log_debug};
use tiri_core::monitor::monitor_parse_owned;
use tiri_core::resize::recalculate_sizes_now;
use tiri_core::shared::client::ClientWeak;
use tiri_core::text::numbers::{Scan, scan_u32, scan_u32_pair};
use tiri_core::winlink::winlink_window;

use crate::shared::command::{
    CMD_AFTERHOOK, CMD_CLIENT_TFLAG, CMD_FIND_PANE, cmd, cmd_entry, cmd_entry_flag,
};
use tiri_core::server_client::Client as _;
use tiri_core::server_fn::{server_redraw_client, server_status_client};
use tiri_core::session::Session;
use tiri_core::shared::abi::{u_char, u_int, uint64_t};
use tiri_core::shared::client::{
    CLIENT_CONTROL, CLIENT_STATUSFORCE, CLIENT_WINDOWSIZECHANGED, ClientRef,
};
use tiri_core::shared::layout::Direction;
use tiri_core::shared::limits::INT_MAX;
use tiri_core::shared::pane::window_pane;
use tiri_core::shared::window::{WINDOW_MAXIMUM, WINDOW_MINIMUM};

use std::ffi::CStr;
use tiri_core::tty::{
    ColourReport, tty_clipboard_query, tty_parse_colour_report, tty_update_client_offset,
};
use tiri_core::window_pane::WindowPane as _;
pub static cmd_refresh_client_entry: cmd_entry = {
    cmd_entry {
        name: c"refresh-client",
        alias: Some(c"refresh"),
        args: args_parse {
            template: c"A:B:cC:Df:r:F:lLRSt:U",
            lower: 0 as ::core::ffi::c_int,
            upper: 1 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-cDlLRSU] [-A pane:state] [-B name:what:format] [-C XxY] [-f flags] [-r pane:report] [-t target-client] [adjustment]",
        source: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        target: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        flags: CMD_AFTERHOOK | CMD_CLIENT_TFLAG,
        exec: Some(|cmd, _, client, _, _, tc, _| {
            Box::pin(cmd_refresh_client_exec(cmd, client, tc))
        }),
    }
};
fn cmd_refresh_client_update_subscription(tc_owner: &ClientRef, value: &CStr) {
    let Some(parsed) = monitor_parse_owned(value) else {
        control_remove_sub(tc_owner, value);
        return;
    };
    control_add_sub(
        tc_owner,
        &parsed.name,
        parsed.type_0,
        parsed.id,
        &parsed.format,
    );
}
fn cmd_refresh_client_control_client_size(
    self_0: &cmd,
    execution_client: &ClientWeak,
    target_client: &ClientWeak,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let tc_owner = target_client.upgrade();
    let mut tc: Option<ClientRef> = tc_owner.clone();
    let size = args_get(args, 'C' as i32 as u_char)
        .expect("-C takes a value")
        .to_bytes();
    let window = cmd_refresh_parse_window(size);
    if let Some((w, Some((x, y)))) = window {
        if x < WINDOW_MINIMUM as u_int
            || x > WINDOW_MAXIMUM as u_int
            || y < WINDOW_MINIMUM as u_int
            || y > WINDOW_MAXIMUM as u_int
        {
            invocation::error(self_0, execution_client, |out| {
                out.write_all(b"size too small or too big")
            });
            return ExecOutcome::err();
        }
        log_debug(format_args!(
            "{}: client {} window @{}: size {}x{}",
            "cmd_refresh_client_control_client_size",
            log_cstr(
                (tc.as_ref().expect("live client").name())
                    .as_deref()
                    .unwrap_or(c"(null)")
            ),
            w,
            x,
            y
        ));
        control_set_window_size(tc.as_ref().expect("live client"), w, x, y);
        tc.as_ref()
            .expect("live client")
            .update_flags(CLIENT_WINDOWSIZECHANGED as uint64_t, 0);
        recalculate_sizes_now(1 as ::core::ffi::c_int);
        return ExecOutcome::ok();
    }
    if let Some((w, None)) = window {
        log_debug(format_args!(
            "{}: client {} window @{}: no size",
            "cmd_refresh_client_control_client_size",
            log_cstr(
                (tc.as_ref().expect("live client").name())
                    .as_deref()
                    .unwrap_or(c"(null)")
            ),
            w
        ));
        control_clear_window_size(tc.as_ref().expect("live client"), w);
        recalculate_sizes_now(1 as ::core::ffi::c_int);
        return ExecOutcome::ok();
    }
    let Some((x, y)) = scan_u32_pair(size, b"", b",").or_else(|| scan_u32_pair(size, b"", b"x"))
    else {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"bad size argument")
        });
        return ExecOutcome::err();
    };
    if x < WINDOW_MINIMUM as u_int
        || x > WINDOW_MAXIMUM as u_int
        || y < WINDOW_MINIMUM as u_int
        || y > WINDOW_MAXIMUM as u_int
    {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"size too small or too big")
        });
        return ExecOutcome::err();
    }
    tc.as_ref().expect("live client").set_control_size(x, y);
    recalculate_sizes_now(1 as ::core::ffi::c_int);
    ExecOutcome::ok()
}
/// `@%u:%ux%u`, or `@%u:` without the size.
fn cmd_refresh_parse_window(size: &[u8]) -> Option<(u_int, Option<(u_int, u_int)>)> {
    let mut size = Scan::new(size);
    size.literal(b"@")?;
    let w = size.conversion(scan_u32)?;
    Some((w, scan_u32_pair(size.rest(), b":", b"x")))
}
fn cmd_refresh_parse_pane(value: &CStr) -> Option<(u_int, &CStr)> {
    let bytes = value.to_bytes();
    if bytes.first() != Some(&b'%') {
        return None;
    }
    let colon = bytes.iter().position(|&byte| byte == b':')?;
    let suffix = cstr_suffix(value, colon + 1);
    let mut prefix = Scan::new(&bytes[..colon]);
    prefix.percent()?;
    let pane = prefix.conversion(scan_u32)?;
    Some((pane, suffix))
}

fn cmd_refresh_client_update_offset(tc_owner: &ClientRef, value: &CStr) {
    let Some((pane, action)) = cmd_refresh_parse_pane(value) else {
        return;
    };
    let Some(pane_owner) = std::rc::Rc::<std::cell::RefCell<window_pane>>::find_by_id(pane) else {
        return;
    };
    match action.to_bytes() {
        b"on" => control_set_pane_on(tc_owner, &pane_owner),
        b"off" => control_set_pane_off(tc_owner, &pane_owner),
        b"continue" => control_continue_pane(tc_owner, &pane_owner),
        b"pause" => control_pause_pane(tc_owner, &pane_owner),
        _ => {}
    }
}

fn cmd_refresh_report(client: &ClientRef, value: &CStr) {
    let Some((pane, report)) = cmd_refresh_parse_pane(value) else {
        return;
    };
    let Some(pane_owner) = std::rc::Rc::<std::cell::RefCell<window_pane>>::find_by_id(pane) else {
        return;
    };
    let Some(colour) = tty_parse_colour_report(client, report.to_bytes()) else {
        return;
    };
    let (mut fg, mut bg) = pane_owner.control_colours();
    match colour {
        ColourReport::Fg(n) => fg = n,
        ColourReport::Bg(n) => bg = n,
    }
    pane_owner.update_control_colours(fg, bg);
}

async fn cmd_refresh_client_exec(
    self_0: &cmd,
    execution_client: &ClientWeak,
    target_client: &ClientWeak,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let tc_owner = target_client.upgrade();
    let mut tc: Option<ClientRef> = tc_owner.clone();
    let mut adjust: u_int = 0;
    if args_has(args, 'c' as i32 as u_char) != 0
        || args_has(args, 'L' as i32 as u_char) != 0
        || args_has(args, 'R' as i32 as u_char) != 0
        || args_has(args, 'U' as i32 as u_char) != 0
        || args_has(args, 'D' as i32 as u_char) != 0
    {
        if args_count(args) == 0 as u_int {
            adjust = 1 as u_int;
        } else {
            let parsed = strtonum(
                args_string(args, 0 as u_int).expect("numeric argument"),
                1 as ::core::ffi::c_longlong,
                INT_MAX as ::core::ffi::c_longlong,
            );
            adjust = parsed.unwrap_or(0) as u_int;
            if let Err(errstr) = parsed {
                invocation::error(self_0, execution_client, |out| {
                    out.write_all(b"adjustment ")?;
                    write_cstr(out, errstr)
                });
                return ExecOutcome::err();
            }
        }
        let client = tc.as_ref().expect("live client");
        if args_has(args, b'c') != 0 {
            client.reset_pan(None);
        } else {
            let window = winlink_window(
                &client
                    .attached_session()
                    .upgrade()
                    .expect("live session")
                    .current_winlink(),
            )
            .expect("current window");
            let direction = if args_has(args, b'L') != 0 {
                Direction::Left
            } else if args_has(args, b'R') != 0 {
                Direction::Right
            } else if args_has(args, b'U') != 0 {
                Direction::Up
            } else {
                Direction::Down
            };
            client.pan_window(&window, direction, adjust);
        }
        tty_update_client_offset(&tc.clone().expect("live client"));
        server_redraw_client(tc.as_ref().expect("live client"));
        return ExecOutcome::ok();
    }
    if args_has(args, 'l' as i32 as u_char) != 0 {
        tty_clipboard_query(tc.as_ref().expect("live client"));
        return ExecOutcome::ok();
    }
    if args_has(args, 'F' as i32 as u_char) != 0 {
        tc.clone()
            .expect("live client")
            .parse_flags(args_get(args, 'F' as i32 as u_char).expect("-F has a value"));
    }
    if args_has(args, 'f' as i32 as u_char) != 0 {
        tc.clone()
            .expect("live client")
            .parse_flags(args_get(args, 'f' as i32 as u_char).expect("-f has a value"));
    }
    if args_has(args, 'r' as i32 as u_char) != 0 {
        cmd_refresh_report(
            tc.as_ref().expect("live client"),
            args_get(args, 'r' as i32 as u_char).expect("-r takes a value"),
        );
    }
    if args_has(args, 'A' as i32 as u_char) != 0 {
        if !(!tc.as_ref().expect("live client").flags() & CLIENT_CONTROL as uint64_t != 0) {
            for av in args_flag_values(args, 'A' as i32 as u_char) {
                cmd_refresh_client_update_offset(
                    &tc.clone().expect("live client"),
                    av.as_string().expect("-A takes a value"),
                );
            }
            return ExecOutcome::ok();
        }
    } else if args_has(args, 'B' as i32 as u_char) != 0 {
        if !(!tc.as_ref().expect("live client").flags() & CLIENT_CONTROL as uint64_t != 0) {
            for av in args_flag_values(args, 'B' as i32 as u_char) {
                cmd_refresh_client_update_subscription(
                    &tc.clone().expect("live client"),
                    av.as_string().expect("-B takes a value"),
                );
            }
            return ExecOutcome::ok();
        }
    } else if args_has(args, 'C' as i32 as u_char) != 0 {
        if !(!tc.as_ref().expect("live client").flags() & CLIENT_CONTROL as uint64_t != 0) {
            return cmd_refresh_client_control_client_size(self_0, execution_client, target_client);
        }
    } else {
        if args_has(args, 'S' as i32 as u_char) != 0 {
            tc.as_ref()
                .expect("live client")
                .update_flags(CLIENT_STATUSFORCE as uint64_t, 0);
            server_status_client(tc.as_ref().expect("live client"));
        } else {
            tc.as_ref()
                .expect("live client")
                .update_flags(CLIENT_STATUSFORCE as uint64_t, 0);
            server_redraw_client(tc.as_ref().expect("live client"));
        }
        return ExecOutcome::ok();
    }
    invocation::error(self_0, execution_client, |out| {
        out.write_all(b"not a control client")
    });
    ExecOutcome::err()
}

#[cfg(test)]
mod ownership_tests {
    use super::{CStr, cmd_refresh_parse_pane, u_int};
    use std::ffi::CString;

    #[test]
    fn pane_argument_keeps_scanf_and_byte_boundaries() {
        for (input, pane, suffix) in [
            (b"%42:on".as_slice(), 42, b"on".as_slice()),
            (b"% +7junk:off", 7, b"off"),
            (b"%-1:pause", u_int::MAX, b"pause"),
            (b"%0:", 0, b""),
            (b"%9:\xff:rest", 9, b"\xff:rest"),
        ] {
            let input = CString::new(input).unwrap();
            let (actual_pane, actual_suffix) = cmd_refresh_parse_pane(&input).unwrap();
            assert_eq!(actual_pane, pane);
            assert_eq!(actual_suffix.to_bytes(), suffix);
        }
        for input in [c"", c"1:on", c"%1", c"%:on", c"%x:on"] {
            assert!(cmd_refresh_parse_pane(input).is_none(), "{input:?}");
        }
        let input = CStr::from_bytes_until_nul(b"%1:on\0:off").unwrap();
        assert_eq!(cmd_refresh_parse_pane(input).unwrap(), (1, c"on"));
    }
}
