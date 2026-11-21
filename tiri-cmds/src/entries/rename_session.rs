use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use crate::shared::command::{
    CMD_AFTERHOOK, CMD_FIND_PANE, CMD_FIND_SESSION, cmd, cmd_entry, cmd_entry_flag,
};
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::{args_parse, args_string};
use tiri_core::shared::client::ClientWeak;

pub static cmd_rename_session_entry: cmd_entry = {
    cmd_entry {
        name: c"rename-session",
        alias: Some(c"rename"),
        args: args_parse {
            template: c"t:",
            lower: 1 as ::core::ffi::c_int,
            upper: 1 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-t target-session] new-name",
        source: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        target: cmd_entry_flag {
            flag: b't',
            type_0: CMD_FIND_SESSION,
            flags: 0 as ::core::ffi::c_int,
        },
        flags: CMD_AFTERHOOK,
        exec: Some(|cmd, ctx, client, _, target, tc, _| {
            Box::pin(cmd_rename_session_exec(cmd, ctx, client, target, tc))
        }),
    }
};
async fn cmd_rename_session_exec(
    command: &cmd,
    cmd_ctx: &Context,
    execution_client: &ClientWeak,
    command_target: &Target,
    target_client: &ClientWeak,
) -> ExecOutcome {
    use tiri_core::session::Session;
    let arguments = cmd_get_args(command);
    let name = args_string(arguments, 0).expect("rename-session argument");
    let expanded = invocation::format_single(
        command,
        cmd_ctx,
        execution_client,
        target_client,
        command_target,
        name,
    );
    let target = command_target.clone();
    let owner = target.session_handle().expect("rename-session target");
    match owner.rename(&expanded) {
        Ok(()) => ExecOutcome::ok(),
        Err(cause) => {
            invocation::error(command, execution_client, |out| {
                out.write_all(cause.as_bytes())
            });
            ExecOutcome::err()
        }
    }
}
