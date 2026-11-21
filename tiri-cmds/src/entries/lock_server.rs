use crate::cmd::cmd_get_entry;
use crate::cmd::invocation::ExecOutcome;
use crate::shared::command::{
    CMD_AFTERHOOK, CMD_CLIENT_TFLAG, CMD_FIND_PANE, CMD_FIND_SESSION, CMD_TARGET_CLIENT_USAGE,
    CMD_TARGET_SESSION_USAGE, cmd, cmd_entry, cmd_entry_flag,
};
use tiri_core::actions::Target;
use tiri_core::arguments::args_parse;
use tiri_core::resize::recalculate_sizes;
use tiri_core::server_fn::{server_lock, server_lock_client, server_lock_session};
use tiri_core::shared::client::ClientWeak;
pub static cmd_lock_server_entry: cmd_entry = {
    cmd_entry {
        name: c"lock-server",
        alias: Some(c"lock"),
        args: args_parse {
            template: c"",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"",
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
        flags: CMD_AFTERHOOK,
        exec: Some(|cmd, _, _, _, target, tc, _| Box::pin(cmd_lock_server_exec(cmd, target, tc))),
    }
};
pub static cmd_lock_session_entry: cmd_entry = {
    cmd_entry {
        name: c"lock-session",
        alias: Some(c"locks"),
        args: args_parse {
            template: c"t:",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: CMD_TARGET_SESSION_USAGE,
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
        exec: Some(|cmd, _, _, _, target, tc, _| Box::pin(cmd_lock_server_exec(cmd, target, tc))),
    }
};
pub static cmd_lock_client_entry: cmd_entry = {
    cmd_entry {
        name: c"lock-client",
        alias: Some(c"lockc"),
        args: args_parse {
            template: c"t:",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: CMD_TARGET_CLIENT_USAGE,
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
        exec: Some(|cmd, _, _, _, target, tc, _| Box::pin(cmd_lock_server_exec(cmd, target, tc))),
    }
};
async fn cmd_lock_server_exec(
    self_0: &cmd,
    command_target: &Target,
    target_client: &ClientWeak,
) -> ExecOutcome {
    let target = command_target.clone();
    let tc_owner = target_client.upgrade();
    if std::ptr::eq(cmd_get_entry(self_0), &cmd_lock_server_entry) {
        server_lock();
    } else if std::ptr::eq(cmd_get_entry(self_0), &cmd_lock_session_entry) {
        server_lock_session(&target.s.upgrade().expect("live target session"));
    } else {
        server_lock_client(tc_owner.as_ref().expect("lock target client"));
    }
    recalculate_sizes();
    ExecOutcome::ok()
}
