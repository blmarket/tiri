use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use crate::shared::command::{
    CMD_AFTERHOOK, CMD_FIND_PANE, CMD_FIND_WINDOW, cmd, cmd_entry, cmd_entry_flag,
};
use tiri_core::actions::Target;
use tiri_core::arguments::{args_has, args_parse, args_string};
use tiri_core::format::bytes::write_cstr;
use tiri_core::server_fn::server_unzoom_window;
use tiri_core::shared::abi::u_int;
use tiri_core::shared::client::ClientWeak;
use tiri_core::window::{LayoutKind, Window as _};
pub static cmd_select_layout_entry: cmd_entry = {
    cmd_entry {
        name: c"select-layout",
        alias: Some(c"selectl"),
        args: args_parse {
            template: c"nt:",
            lower: 0 as ::core::ffi::c_int,
            upper: 1 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-n] [-t target-window] [layout-name]",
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
            Box::pin(cmd_select_layout_exec(cmd, client, target))
        }),
    }
};

/// Arrange the window in the named layout, the next one with -n, or afresh
/// in its current one.
async fn cmd_select_layout_exec(
    self_0: &cmd,
    execution_client: &ClientWeak,
    command_target: &Target,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let target = command_target.clone();
    let window_owner = target.w.upgrade().expect("live layout window");
    server_unzoom_window(&window_owner);
    let current = window_owner.layout();
    let kind = if args_has(args, b'n') != 0 {
        Some(current.next())
    } else if let Some(name) = args_string(args, 0 as u_int) {
        LayoutKind::from_name(name)
    } else {
        Some(current)
    };
    let result = match kind {
        Some(kind) => {
            window_owner.set_layout(kind);
            ExecOutcome::ok()
        }
        None => {
            let name = args_string(args, 0 as u_int).expect("named layout");
            invocation::error(self_0, execution_client, |out| {
                out.write_all(b"unknown layout: ")?;
                write_cstr(out, &*name)
            });
            ExecOutcome::err()
        }
    };
    drop(window_owner);
    result
}
