use crate::cmd::invocation::{self, ExecOutcome};
use crate::shared::command::{CMD_AFTERHOOK, CMD_FIND_PANE, cmd, cmd_entry, cmd_entry_flag};
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::args_parse;
use tiri_core::format::bytes::write_cstr;
use tiri_core::shared::client::ClientWeak;
use tiri_core::window_pane::WindowPane;

pub static cmd_pipe_pane_entry: cmd_entry = {
    cmd_entry {
        name: c"pipe-pane",
        alias: Some(c"pipep"),
        args: args_parse {
            template: c"IOot:",
            lower: 0 as ::core::ffi::c_int,
            upper: 1 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-IOo] [-t target-pane] [shell-command]",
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
        exec: Some(|cmd, ctx, client, _, target, tc, _| {
            Box::pin(cmd_pipe_pane_exec(cmd, ctx, client, target, tc))
        }),
    }
};
async fn cmd_pipe_pane_exec(
    command: &cmd,
    cmd_ctx: &Context,
    execution_client: &ClientWeak,
    command_target: &Target,
    target_client: &ClientWeak,
) -> ExecOutcome {
    let cf = invocation::format(command, cmd_ctx, execution_client);
    let (target, tc) = {
        (
            command_target.clone(),
            target_client.upgrade(),
        )
    };
    let pane = target.wp.upgrade().expect("live pipe target pane");
    match pane.pipe(crate::cmd::cmd_get_args(command), Some(&cf), tc.as_ref(), &target) {
        Ok(()) => ExecOutcome::ok(),
        Err(err) => {
            invocation::error(command, execution_client, |out| write_cstr(out, &*err));
            ExecOutcome::err()
        }
    }
}
