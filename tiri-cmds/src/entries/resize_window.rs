use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use crate::shared::command::{
    CMD_AFTERHOOK, CMD_FIND_PANE, CMD_FIND_WINDOW, cmd, cmd_entry, cmd_entry_flag,
};
use tiri_core::actions::Target;
use tiri_core::arguments::{args_count, args_has, args_parse, args_string, args_strtonum_result};
use tiri_core::compat::strtonum::strtonum;
use tiri_core::format::bytes::write_cstr;
use tiri_core::resize::{default_window_size, recalculate_size};
use tiri_core::shared::abi::{u_char, u_int};
use tiri_core::shared::client::ClientWeak;
use tiri_core::shared::limits::INT_MAX;
use tiri_core::shared::session::SessionRef;
use tiri_core::shared::window::{WINDOW_MAXIMUM, WINDOW_MINIMUM, WINDOW_SIZE_LARGEST, winlink};
use tiri_core::window::Window as _;
use tiri_core::winlink::winlink_window;

pub const WINDOW_SIZE_SMALLEST: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
pub static cmd_resize_window_entry: cmd_entry = {
    cmd_entry {
        name: c"resize-window",
        alias: Some(c"resizew"),
        args: args_parse {
            template: c"aADLRt:Ux:y:",
            lower: 0 as ::core::ffi::c_int,
            upper: 1 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-aADLRU] [-x width] [-y height] [-t target-window] [adjustment]",
        source: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        target: cmd_entry_flag {
            flag: b't',
            type_0: CMD_FIND_WINDOW,
            flags: 0 as ::core::ffi::c_int,
        },
        flags: CMD_AFTERHOOK,
        exec: Some(|cmd, _, client, _, target, _, _| {
            Box::pin(cmd_resize_window_exec(cmd, client, target))
        }),
    }
};
async fn cmd_resize_window_exec(
    self_0: &cmd,
    execution_client: &ClientWeak,
    command_target: &Target,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let target = command_target.clone();
    let mut wl: tiri_core::refbox::Weak<winlink> = target.winlink_handle();
    let window_owner = winlink_window(&wl).expect("resize target window");
    let result = (|| {
        let mut s: Option<SessionRef> = target.session_handle();
        let mut adjust: u_int = 0;
        let mut sx: u_int = 0;
        let mut sy: u_int = 0;
        let mut xpixel: u_int = 0 as u_int;
        let mut ypixel: u_int = 0 as u_int;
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
        sx = window_owner.size().0;
        sy = window_owner.size().1;
        if args_has(args, 'x' as i32 as u_char) != 0 {
            sx = match args_strtonum_result(
                args,
                'x' as i32 as u_char,
                WINDOW_MINIMUM as ::core::ffi::c_longlong,
                WINDOW_MAXIMUM as ::core::ffi::c_longlong,
            ) {
                Ok(value) => value as u_int,
                Err(error) => {
                    invocation::error(self_0, execution_client, |out| {
                        out.write_all(b"width ")?;
                        write_cstr(out, error.message())
                    });
                    return ExecOutcome::err();
                }
            };
        }
        if args_has(args, 'y' as i32 as u_char) != 0 {
            sy = match args_strtonum_result(
                args,
                'y' as i32 as u_char,
                WINDOW_MINIMUM as ::core::ffi::c_longlong,
                WINDOW_MAXIMUM as ::core::ffi::c_longlong,
            ) {
                Ok(value) => value as u_int,
                Err(error) => {
                    invocation::error(self_0, execution_client, |out| {
                        out.write_all(b"height ")?;
                        write_cstr(out, error.message())
                    });
                    return ExecOutcome::err();
                }
            };
        }
        if args_has(args, 'L' as i32 as u_char) != 0 {
            if sx >= adjust {
                sx = sx.wrapping_sub(adjust);
            }
        } else if args_has(args, 'R' as i32 as u_char) != 0 {
            sx = sx.wrapping_add(adjust);
        } else if args_has(args, 'U' as i32 as u_char) != 0 {
            if sy >= adjust {
                sy = sy.wrapping_sub(adjust);
            }
        } else if args_has(args, 'D' as i32 as u_char) != 0 {
            sy = sy.wrapping_add(adjust);
        }
        if args_has(args, 'A' as i32 as u_char) != 0 {
            default_window_size(
                None,
                s.as_ref().expect("live session"),
                Some(&window_owner),
                &mut sx,
                &mut sy,
                &mut xpixel,
                &mut ypixel,
                WINDOW_SIZE_LARGEST,
            );
        } else if args_has(args, 'a' as i32 as u_char) != 0 {
            default_window_size(
                None,
                s.as_ref().expect("live session"),
                Some(&window_owner),
                &mut sx,
                &mut sy,
                &mut xpixel,
                &mut ypixel,
                WINDOW_SIZE_SMALLEST,
            );
        }
        window_owner.set_manual_size(sx, sy);
        recalculate_size(&window_owner, 1 as ::core::ffi::c_int);
        ExecOutcome::ok()
    })();
    drop(window_owner);
    result
}
