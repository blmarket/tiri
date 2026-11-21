use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use crate::shared::command::{CMD_AFTERHOOK, CMD_FIND_PANE, cmd, cmd_entry, cmd_entry_flag};
use std::ffi::CStr;
use tiri_core::actions::Target;
use tiri_core::arguments::{args_get, args_has, args_parse};
use tiri_core::format::bytes::write_cstr;
use tiri_core::paste::{paste_buffer_data, paste_free, paste_get_name, paste_get_top};
use tiri_core::shared::abi::u_char;
use tiri_core::shared::client::ClientWeak;
use tiri_core::window_pane::WindowPane as _;
pub static cmd_paste_buffer_entry: cmd_entry = {
    cmd_entry {
        name: c"paste-buffer",
        alias: Some(c"pasteb"),
        args: args_parse {
            template: c"db:prSs:t:",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-dprS] [-s separator] [-b buffer-name] [-t target-pane]",
        source: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        target: cmd_entry_flag {
            flag: b't',
            type_0: CMD_FIND_PANE,
            flags: 0 as ::core::ffi::c_int,
        },
        flags: CMD_AFTERHOOK,
        exec: Some(|cmd, _, client, _, target, _, _| {
            Box::pin(cmd_paste_buffer_exec(cmd, client, target))
        }),
    }
};
async fn cmd_paste_buffer_exec(
    self_0: &cmd,
    execution_client: &ClientWeak,
    command_target: &Target,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let target = command_target.clone();
    let pane_owner = target.pane_handle().expect("paste target pane");
    let pb;
    let mut bufname: Option<&CStr> = None;
    let mut bracket: ::core::ffi::c_int = args_has(args, 'p' as i32 as u_char);
    if !pane_owner.has_tty() || pane_owner.has_exited() {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"target pane has exited")
        });
        return ExecOutcome::err();
    }
    bufname = None;
    if args_has(args, 'b' as i32 as u_char) != 0 {
        bufname = args_get(args, 'b' as i32 as u_char);
    }
    if let Some(bufname) = bufname {
        pb = paste_get_name(bufname);
        if pb.is_none() {
            invocation::error(self_0, execution_client, |out| {
                out.write_all(b"no buffer ")?;
                write_cstr(out, bufname)
            });
            return ExecOutcome::err();
        }
    } else {
        pb = paste_get_top(None);
    }
    let Some(pb) = pb else {
        return ExecOutcome::ok();
    };
    let separator = args_get(args, b's')
        .unwrap_or(if args_has(args, b'r') != 0 {
            c"\n"
        } else {
            c"\r"
        })
        .to_bytes();
    let bytes = {
        let buffer = pb.try_borrow().expect("live paste buffer");
        paste_buffer_data(&buffer).unwrap_or_default().to_vec()
    };
    pane_owner.paste_buffer(&bytes, separator, bracket != 0, args_has(args, b'S') != 0);
    if args_has(args, 'd' as i32 as u_char) != 0 {
        paste_free(&pb);
    }
    ExecOutcome::ok()
}
