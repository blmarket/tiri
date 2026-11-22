use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use crate::shared::command::{CMD_FIND_PANE, cmd, cmd_entry, cmd_entry_flag};
use std::ffi::CStr;
use tiri_core::actions::Context;
use tiri_core::arguments::{args, args_get, args_has, args_parse, args_string};
use tiri_core::format::bytes::write_cstr;
use tiri_core::hooks::hooks_valid_event_name;
use tiri_core::shared::abi::{u_char, u_int};
use tiri_core::shared::client::ClientWeak;
use tiri_core::wait::{
    wait_channel_list, wait_channel_lock, wait_channel_signal, wait_channel_unlock,
    wait_channel_wait, wait_channel_wake, wait_event_list, wait_event_wait, wait_event_wake,
};

pub static cmd_wait_for_entry: cmd_entry = {
    cmd_entry {
        name: c"wait-for",
        alias: Some(c"wait"),
        args: args_parse {
            template: c"EF:LSUlvw:",
            lower: 1 as ::core::ffi::c_int,
            upper: 1 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-ELSUlv] [-F format] [-w waiter] name",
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
        flags: 0 as ::core::ffi::c_int,
        exec: Some(|cmd, ctx, client, _, _, _, event| {
            Box::pin(cmd_wait_for_exec(cmd, ctx, client, event))
        }),
    }
};

async fn cmd_wait_for_exec(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &mut ClientWeak,
    on_event: &mut invocation::HandleEvent<'_>,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let name: &CStr = args_string(args, 0 as u_int).expect("argument is present");
    if args_has(args, 'E' as i32 as u_char) != 0 {
        return cmd_wait_for_event(self_0, cmd_ctx, execution_client, on_event, name, args).await;
    }
    if args_has(args, 'l' as i32 as u_char) != 0 {
        for owner in wait_channel_list(name) {
            invocation::print(execution_client, |out| write_cstr(out, owner.as_c_str()));
        }
        return ExecOutcome::ok();
    }
    if args_has(args, 'w' as i32 as u_char) != 0 {
        let client_name: &CStr = args_get(args, 'w' as i32 as u_char).expect("-w has a value");
        wait_channel_wake(name, client_name);
        return ExecOutcome::ok();
    }
    if args_has(args, 'S' as i32 as u_char) != 0 {
        wait_channel_signal(name);
        return ExecOutcome::ok();
    }
    if args_has(args, 'L' as i32 as u_char) != 0 {
        let c = execution_client.upgrade();
        let res = wait_channel_lock(c.as_ref(), cmd_ctx.client.clone(), name);
        drop(c);
        return match res {
            Ok(Some(fut)) => {
                on_event(cmd_ctx, execution_client, invocation::CommandEvent::Suspend);
                fut.await;
                ExecOutcome::ok()
            }
            Ok(None) => ExecOutcome::ok(),
            Err(err) => {
                invocation::error(self_0, execution_client, |out| write_cstr(out, err));
                ExecOutcome::err()
            }
        };
    }
    if args_has(args, 'U' as i32 as u_char) != 0 {
        return match wait_channel_unlock(name) {
            Ok(()) => ExecOutcome::ok(),
            Err(err) => {
                invocation::error(self_0, execution_client, |out| write_cstr(out, &*err));
                ExecOutcome::err()
            }
        };
    }
    let c = execution_client.upgrade();
    let res = wait_channel_wait(c.as_ref(), cmd_ctx.client.clone(), name);
    drop(c);
    match res {
        Ok(Some(fut)) => {
            on_event(cmd_ctx, execution_client, invocation::CommandEvent::Suspend);
            fut.await;
            ExecOutcome::ok()
        }
        Ok(None) => ExecOutcome::ok(),
        Err(err) => {
            invocation::error(self_0, execution_client, |out| write_cstr(out, err));
            ExecOutcome::err()
        }
    }
}

async fn cmd_wait_for_event(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &mut ClientWeak,
    on_event: &mut invocation::HandleEvent<'_>,
    name: &CStr,
    args: &args,
) -> ExecOutcome {
    let filter: Option<&CStr> = args_get(args, 'F' as i32 as u_char);
    if hooks_valid_event_name(name) == 0 {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"invalid event: ")?;
            write_cstr(out, name)
        });
        return ExecOutcome::err();
    }
    if args_has(args, 'l' as i32 as u_char) != 0 {
        for owner in wait_event_list(name) {
            invocation::print(execution_client, |out| write_cstr(out, owner.as_c_str()));
        }
        return ExecOutcome::ok();
    }
    if args_has(args, 'w' as i32 as u_char) != 0 {
        let client_name: &CStr = args_get(args, 'w' as i32 as u_char).expect("-w has a value");
        return match wait_event_wake(name, client_name) {
            Ok(()) => ExecOutcome::ok(),
            Err(err) => {
                invocation::error(self_0, execution_client, |out| write_cstr(out, &*err));
                ExecOutcome::err()
            }
        };
    }
    let c = execution_client.upgrade();
    let format = filter.map(|_| invocation::format(self_0, cmd_ctx, execution_client));
    let res = wait_event_wait(
        c.as_ref(),
        cmd_ctx.client.clone(),
        format,
        name,
        filter,
        args_has(args, 'v' as i32 as u_char),
    );
    drop(c);
    match res {
        Ok(fut) => {
            on_event(cmd_ctx, execution_client, invocation::CommandEvent::Suspend);
            fut.await;
            ExecOutcome::ok()
        }
        Err(err) => {
            invocation::error(self_0, execution_client, |out| write_cstr(out, err));
            ExecOutcome::err()
        }
    }
}
