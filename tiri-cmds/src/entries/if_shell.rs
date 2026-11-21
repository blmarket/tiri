use crate::arguments::{args_make_commands, args_make_commands_now, args_make_commands_prepare};
use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use crate::cmd::parse::cmd_parse_error_uppercase_first;
use crate::shared::command::{
    CMD_FIND_CANFAIL, CMD_FIND_PANE, cmd, cmd_entry, cmd_entry_flag, cmd_list,
};
use std::ffi::CString;
use std::rc::Rc;
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::{
    ARGS_PARSE_COMMANDS_OR_STRING, ARGS_PARSE_STRING, ArgsParseError, args, args_count, args_has,
    args_parse, args_parse_type, args_string,
};
use tiri_core::format::bytes::write_cstr;
use tiri_core::job::job_run;
use tiri_core::server_client::Client as _;
use tiri_core::shared::abi::{u_char, u_int};
use tiri_core::shared::client::{ClientRef, ClientWeak};
use tiri_core::shared::job::JobCompletion;
use tiri_core::shared::session::SessionRef;
use tiri_core::status::status_message_set;

pub static cmd_if_shell_entry: cmd_entry = {
    cmd_entry {
        name: c"if-shell",
        alias: Some(c"if"),
        args: args_parse {
            template: c"bFt:",
            lower: 2 as ::core::ffi::c_int,
            upper: 3 as ::core::ffi::c_int,
            cb: Some(cmd_if_shell_args_parse),
        },
        usage: c"[-bF] [-t target-pane] shell-command command [command]",
        source: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        target: cmd_entry_flag {
            flag: b't',
            type_0: CMD_FIND_PANE,
            flags: CMD_FIND_CANFAIL,
        },
        flags: 0 as ::core::ffi::c_int,
        exec: Some(|cmd, ctx, client, _, target, tc, event| {
            Box::pin(cmd_if_shell_exec(cmd, ctx, client, target, tc, event))
        }),
    }
};

fn cmd_if_shell_args_parse(_args: &args, idx: u_int) -> Result<args_parse_type, ArgsParseError> {
    if idx == 1 as u_int || idx == 2 as u_int {
        return Ok(ARGS_PARSE_COMMANDS_OR_STRING);
    }
    Ok(ARGS_PARSE_STRING)
}

async fn cmd_if_shell_exec(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &mut ClientWeak,
    command_target: &Target,
    target_client: &ClientWeak,
    on_event: &mut invocation::HandleEvent<'_>,
) -> ExecOutcome {
    let queue_client = execution_client.upgrade();
    let args = cmd_get_args(self_0);
    let tc_owner = target_client.upgrade();
    let s: Option<SessionRef> = command_target.session_handle();
    let count: u_int = args_count(args);
    let wait: ::core::ffi::c_int =
        (args_has(args, 'b' as i32 as u_char) == 0) as ::core::ffi::c_int;
    let shellcmd = invocation::format_single(
        self_0,
        cmd_ctx,
        execution_client,
        target_client,
        command_target,
        args_string(args, 0 as u_int).unwrap_or(c""),
    );
    if args_has(args, 'F' as i32 as u_char) != 0 {
        let cmdlist = if !matches!(shellcmd.as_bytes().first(), None | Some(b'0')) {
            args_make_commands_now(
                self_0,
                cmd_ctx,
                execution_client,
                command_target,
                target_client,
                1 as u_int,
                0 as ::core::ffi::c_int,
            )
        } else if count == 3 as u_int {
            args_make_commands_now(
                self_0,
                cmd_ctx,
                execution_client,
                command_target,
                target_client,
                2 as u_int,
                0 as ::core::ffi::c_int,
            )
        } else {
            return ExecOutcome::ok();
        };
        let Some(cmdlist) = cmdlist else {
            return ExecOutcome::err();
        };
        return ExecOutcome::commands(cmdlist);
    }
    let mut then_branch = args_make_commands_prepare(
        self_0,
        cmd_ctx,
        execution_client,
        command_target,
        target_client,
        1,
        None,
        wait,
        0,
    );
    let mut else_branch = (count == 3).then(|| {
        args_make_commands_prepare(
            self_0,
            cmd_ctx,
            execution_client,
            command_target,
            target_client,
            2,
            None,
            wait,
            0,
        )
    });
    let mut compile_branch = move |completion: JobCompletion| {
        let branch = if completion.status.success() {
            Some(then_branch.as_mut())
        } else {
            else_branch.as_deref_mut()
        };
        branch
            .map(|state| args_make_commands(state, &Vec::new()))
            .transpose()
    };
    let cwd = ClientRef::working_directory(queue_client.as_ref(), s.as_ref());
    let job = job_run(
        Some(shellcmd.as_c_str()),
        &Vec::new(),
        None,
        s.as_ref(),
        cwd.as_deref(),
        None,
        None,
        None,
        0 as ::core::ffi::c_int,
        -(1 as ::core::ffi::c_int),
        -(1 as ::core::ffi::c_int),
    );
    if job.is_empty() {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"failed to run command: ")?;
            write_cstr(out, &*shellcmd)
        });
        return ExecOutcome::err();
    }
    if wait == 0 {
        job.try_borrow_mut()
            .expect("newly registered job")
            .completecb = Some(Box::new(move |completion| {
            cmd_if_shell_background_done(tc_owner.as_ref(), compile_branch(completion));
        }));
        return ExecOutcome::ok();
    }
    let source = self_0.file.clone().map(|file| (file, self_0.line));
    let (done, completed) = tiri_core::tiri_rt::oneshot::channel();
    job.try_borrow_mut()
        .expect("newly registered job")
        .completecb = Some(Box::new(move |completion| {
        let commands = match compile_branch(completion) {
            Ok(commands) => commands,
            Err(error) => {
                ClientRef::report_error(
                    queue_client.as_ref(),
                    source.as_ref().map(|(file, line)| (file.as_c_str(), *line)),
                    |out| write_cstr(out, error.as_deref()),
                );
                None
            }
        };
        let _ = done.send(commands);
    }));
    drop(s);
    drop(tc_owner);
    on_event(cmd_ctx, execution_client, invocation::CommandEvent::Suspend);
    let Some(commands) = completed.await else {
        return std::future::pending().await;
    };
    match commands {
        Some(commands) => ExecOutcome::commands(commands),
        None => ExecOutcome::ok(),
    }
}

fn cmd_if_shell_background_done(
    client: Option<&ClientRef>,
    branch: Result<Option<Rc<cmd_list>>, Option<CString>>,
) {
    match branch {
        Ok(Some(commands)) => {
            let owner = client.map_or_else(std::rc::Weak::new, Rc::downgrade);
            let ctx = Context::new(owner, None, None, 0);
            crate::cmd::run::spawn(client, commands, ctx);
        }
        Ok(None) => {}
        Err(mut error) => {
            cmd_parse_error_uppercase_first(&mut error);
            status_message_set(client, -1, 1, 0, 0, |out| write_cstr(out, error.as_deref()));
        }
    }
}
