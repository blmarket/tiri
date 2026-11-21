use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use crate::shared::command::{
    CMD_AFTERHOOK, CMD_FIND_PANE, CMD_FIND_WINDOW, cmd, cmd_entry, cmd_entry_flag,
};
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::{args_parse, args_string};
use tiri_core::format::bytes::write_cstr;
use tiri_core::options::options_set_number;
use tiri_core::server_fn::{server_redraw_window_borders, server_status_window};
use tiri_core::shared::abi::u_int;
use tiri_core::shared::client::ClientWeak;
use tiri_core::shared::window::winlink;
use tiri_core::tmux::check_name;
use tiri_core::window::Window;
use tiri_core::winlink::winlink_window;
pub static cmd_rename_window_entry: cmd_entry = {
    cmd_entry {
        name: c"rename-window",
        alias: Some(c"renamew"),
        args: args_parse {
            template: c"t:",
            lower: 1 as ::core::ffi::c_int,
            upper: 1 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-t target-window] new-name",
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
        exec: Some(|cmd, ctx, client, _, target, tc, _| {
            Box::pin(cmd_rename_window_exec(cmd, ctx, client, target, tc))
        }),
    }
};
async fn cmd_rename_window_exec(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &ClientWeak,
    command_target: &Target,
    target_client: &ClientWeak,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let target = command_target.clone();
    let mut wl: tiri_core::refbox::Weak<winlink> = target.winlink_handle();
    let name = invocation::format_single(
        self_0,
        cmd_ctx,
        execution_client,
        target_client,
        command_target,
        args_string(args, 0 as u_int).unwrap_or(c""),
    );
    if !check_name(&name) {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"invalid window name: ")?;
            write_cstr(out, &*name)
        });
        return ExecOutcome::err();
    }
    let window = winlink_window(&wl).expect("target window").clone();
    window.rename(&name, false);
    options_set_number(&mut window.borrow_options_mut(), c"automatic-rename", 0);
    server_redraw_window_borders((winlink_window(&wl).as_ref()).expect("live window"));
    server_status_window((winlink_window(&wl).as_ref()).expect("live window"));
    drop(window);
    ExecOutcome::ok()
}
