use crate::arguments::args_make_commands_now;
use crate::cmd::invocation::{self, ExecOutcome};
use crate::cmd::{cmd_get_args, cmd_list_first};
use crate::shared::command::{
    CMD_CLIENT_TFLAG, CMD_FIND_PANE, cmd, cmd_entry, cmd_entry_flag, cmd_list,
};
use std::ffi::CString;
use std::rc::Rc;
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::{
    ARGS_PARSE_COMMANDS_OR_STRING, ArgsParseError, args, args_get, args_has, args_parse,
    args_parse_type,
};
use tiri_core::server_client::Client as _;
use tiri_core::shared::abi::{u_char, u_int};
use tiri_core::shared::client::{ClientRef, ClientWeak};
use tiri_core::shared::prompt::{PROMPT_CLOSE, PROMPT_SINGLE, PROMPT_TYPE_COMMAND};
use tiri_core::shared::status::status_prompt_input_cb;
use tiri_core::status::status_prompt_set;
use tiri_core::tiri_rt::oneshot;

pub static cmd_confirm_before_entry: cmd_entry = {
    cmd_entry {
        name: c"confirm-before",
        alias: Some(c"confirm"),
        args: args_parse {
            template: c"bc:p:t:y",
            lower: 1 as ::core::ffi::c_int,
            upper: 1 as ::core::ffi::c_int,
            cb: Some(cmd_confirm_before_args_parse),
        },
        usage: c"[-by] [-c confirm-key] [-p prompt] [-t target-client] command",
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
        flags: CMD_CLIENT_TFLAG,
        exec: Some(|cmd, ctx, client, _, target, tc, event| {
            Box::pin(cmd_confirm_before_exec(cmd, ctx, client, target, tc, event))
        }),
    }
};

fn cmd_confirm_before_args_parse(
    _args: &args,
    _idx: u_int,
) -> Result<args_parse_type, ArgsParseError> {
    Ok(ARGS_PARSE_COMMANDS_OR_STRING)
}

async fn cmd_confirm_before_exec(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &mut ClientWeak,
    command_target: &Target,
    target_client: &ClientWeak,
    on_event: &mut invocation::HandleEvent<'_>,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let tc = target_client.upgrade();
    let wait: ::core::ffi::c_int =
        (args_has(args, 'b' as i32 as u_char) == 0) as ::core::ffi::c_int;
    let Some(cmdlist) = args_make_commands_now(
        self_0,
        cmd_ctx,
        execution_client,
        command_target,
        target_client,
        0,
        1,
    ) else {
        return ExecOutcome::err();
    };
    let default_yes = args_has(args, b'y') != 0;
    let confirm_key = match args_get(args, b'c').map(|key| key.to_bytes()) {
        None => b'y',
        Some(&[key @ 32..=126]) => key,
        Some(_) => {
            invocation::error(self_0, execution_client, |out| {
                out.write_all(b"invalid confirm key")
            });
            return ExecOutcome::err();
        }
    };
    let new_prompt = if let Some(prompt) = args_get(args, 'p' as i32 as u_char) {
        let mut bytes = prompt.to_bytes().to_vec();
        bytes.push(b' ');
        CString::new(bytes).expect("C string prompt contains no interior NUL")
    } else {
        let cmd = cmd_list_first(&cmdlist)
            .expect("confirmation command")
            .entry
            .name;
        let mut bytes = b"Confirm '".to_vec();
        bytes.extend_from_slice(cmd.to_bytes());
        bytes.extend_from_slice(b"'? (");
        bytes.push(confirm_key);
        bytes.extend_from_slice(b"/n) ");
        CString::new(bytes).expect("C string command and validated key contain no interior NUL")
    };
    let target = command_target.clone();
    if wait != 0 {
        let (answer, answered) = oneshot::channel();
        let inputcb = waiting_callback(confirm_key, default_yes, cmd_ctx.client.clone(), answer);
        status_prompt_set(
            &tc.expect("live client"),
            Some(&target),
            &new_prompt,
            None,
            inputcb,
            None,
            PROMPT_SINGLE,
            PROMPT_TYPE_COMMAND,
        );
        drop(target);
        drop(new_prompt);
        cmd_confirm_before_wait(cmd_ctx, execution_client, on_event, answered, cmdlist).await
    } else {
        let inputcb = background_callback(confirm_key, default_yes, cmdlist);
        status_prompt_set(
            &tc.expect("live client"),
            Some(&target),
            &new_prompt,
            None,
            inputcb,
            None,
            PROMPT_SINGLE,
            PROMPT_TYPE_COMMAND,
        );
        ExecOutcome::ok()
    }
}

async fn cmd_confirm_before_wait(
    cmd_ctx: &Context,
    execution_client: &mut ClientWeak,
    on_event: &mut invocation::HandleEvent<'_>,
    answered: oneshot::Receiver<bool>,
    cmdlist: Rc<cmd_list>,
) -> ExecOutcome {
    on_event(cmd_ctx, execution_client, invocation::CommandEvent::Suspend);
    let Some(confirmed) = answered.await else {
        drop(cmdlist);
        return std::future::pending().await;
    };
    if confirmed {
        ExecOutcome::commands(cmdlist)
    } else {
        drop(cmdlist);
        ExecOutcome::ok()
    }
}

fn waiting_callback(
    confirm_key: u8,
    default_yes: bool,
    waiter: ClientWeak,
    answer: oneshot::Sender<bool>,
) -> status_prompt_input_cb {
    confirmation_callback(confirm_key, default_yes, move |_, confirmed| {
        if let Some(client) = waiter
            .upgrade()
            .filter(|client| !client.is_dead() && client.attached_session().upgrade().is_none())
        {
            client.set_return_value(if confirmed { 0 } else { 1 });
        }
        let _ = answer.send(confirmed);
    })
}

fn background_callback(
    confirm_key: u8,
    default_yes: bool,
    cmdlist: Rc<cmd_list>,
) -> status_prompt_input_cb {
    confirmation_callback(confirm_key, default_yes, move |client, confirmed| {
        if confirmed {
            let ctx = Context::new(Rc::downgrade(client), None, None, 0);
            crate::cmd::run::spawn(Some(client), cmdlist, ctx);
        }
    })
}

fn confirmation_callback(
    confirm_key: u8,
    default_yes: bool,
    reply: impl FnOnce(&ClientRef, bool) + 'static,
) -> status_prompt_input_cb {
    let mut reply = Some(reply);
    Some(Box::new(move |client, text, _key| {
        let client = client.expect("live client");
        if let Some(reply) = reply.take() {
            let confirmed = !client.is_dead()
                && text.is_some_and(|text| match text.to_bytes() {
                    &[key] => key == confirm_key || (key == b'\r' && default_yes),
                    _ => false,
                });
            reply(client, confirmed);
        }
        PROMPT_CLOSE
    }))
}

#[cfg(test)]
mod confirm_before_tests {
    use super::{
        ClientRef, PROMPT_CLOSE, Rc, background_callback, cmd_confirm_before_wait, cmd_list,
        oneshot, status_prompt_input_cb, waiting_callback,
    };
    use crate::cmd::cmd_list_new;
    use crate::cmd::invocation::ExecOutcome;
    use crate::cmd::run::test_harness::spawn_invocation;
    use std::cell::Cell;
    use std::rc::Weak;
    use tiri_core::server_client::Client as _;
    use tiri_core::server_client::queue_test_clients as clients;
    use tiri_core::server_client::queue_test_clients::return_value;
    use tiri_core::shared::client::CLIENT_DEAD;
    use tiri_core::shared::prompt::PROMPT_KEY_NOT_HANDLED;

    fn append_wait(
        runtime: &mut tiri_core::reactor::TestRuntime,
        owner: &ClientRef,
        default_yes: bool,
    ) -> (Weak<()>, status_prompt_input_cb, Weak<cmd_list>) {
        let (answer, answered) = oneshot::channel();
        let cmdlist = Rc::new(cmd_list_new());
        let list = Rc::downgrade(&cmdlist);
        let item = spawn_invocation(Some(owner), move |_, cmd_ctx, execution_client, _, _, _, on_event| {
            Box::pin(cmd_confirm_before_wait(cmd_ctx, execution_client, on_event, answered, cmdlist))
        });
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        let callback = waiting_callback(b'y', default_yes, Rc::downgrade(owner), answer);
        (item, callback, list)
    }

    fn append_flag(owner: &ClientRef) -> Rc<Cell<bool>> {
        let ran = Rc::new(Cell::new(false));
        let flag = ran.clone();
        spawn_invocation(Some(owner), move |_, _, _, _, _, _, _| {
            Box::pin(async move {
                flag.set(true);
                ExecOutcome::ok()
            })
        });
        ran
    }

    #[test]
    fn the_answer_schedules_the_continuation() {
        tiri_core::actions::install(&crate::ENGINE);
        let mut runtime = tiri_core::reactor::TestRuntime::new().unwrap();
        for (default_yes, answer, confirmed) in [
            (false, Some(c"y"), true),
            (false, Some(c"n"), false),
            (false, Some(c"\r"), false),
            (true, Some(c"\r"), true),
            (true, None, false),
        ] {
            let owner = clients::with_queue();
            let (head, callback, list) = append_wait(&mut runtime, &owner, default_yes);
            let mut callback = callback.expect("confirmation callback");
            let ran = append_flag(&owner);
            owner.set_return_value(-1);
            assert_eq!(
                callback(Some(&owner), answer, PROMPT_KEY_NOT_HANDLED),
                PROMPT_CLOSE
            );
            assert_eq!(return_value(&owner), (!confirmed).into());
            assert!(head.upgrade().is_some() && !ran.get());
            runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
            assert!(list.upgrade().is_none(), "the continuation finished");
            assert!(head.upgrade().is_none() && ran.get());
            callback(Some(&owner), Some(c"y"), PROMPT_KEY_NOT_HANDLED);
            runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        }
    }

    #[test]
    fn a_prompt_freed_unanswered_releases_the_data_and_parks() {
        tiri_core::actions::install(&crate::ENGINE);
        let mut runtime = tiri_core::reactor::TestRuntime::new().unwrap();
        let owner = clients::with_queue();
        let (head, callback, list) = append_wait(&mut runtime, &owner, false);
        let ran = append_flag(&owner);
        owner.set_return_value(-1);
        drop(callback);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(list.upgrade().is_none(), "the command list is released");
        assert!(head.upgrade().is_some() && !ran.get());
        assert_eq!(return_value(&owner), -1);
        owner.update_flags(CLIENT_DEAD as u64, 0);
        drop(owner);
        assert!(head.upgrade().is_none());
    }

    #[test]
    fn an_answer_after_the_waiting_client_is_freed_queues_nothing() {
        tiri_core::actions::install(&crate::ENGINE);
        let mut runtime = tiri_core::reactor::TestRuntime::new().unwrap();
        let owner = clients::with_queue();
        let answering = clients::with_queue();
        let (head, callback, list) = append_wait(&mut runtime, &owner, false);
        owner.update_flags(CLIENT_DEAD as u64, 0);
        let client = Rc::downgrade(&owner);
        drop(owner);
        assert!(client.upgrade().is_none());
        assert!(head.upgrade().is_none() && list.upgrade().is_none());
        assert_eq!(
            callback.expect("confirmation callback")(
                Some(&answering),
                Some(c"y"),
                PROMPT_KEY_NOT_HANDLED,
            ),
            PROMPT_CLOSE
        );
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
    }

    #[test]
    fn a_background_confirmation_is_appended_to_the_answering_client() {
        tiri_core::actions::install(&crate::ENGINE);
        let mut runtime = tiri_core::reactor::TestRuntime::new().unwrap();
        for answer in [c"n", c"y"] {
            let answering = clients::with_queue();
            answering.enqueue(std::future::pending());
            let commands = Rc::new(cmd_list_new());
            let list = Rc::downgrade(&commands);
            let mut callback =
                background_callback(b'y', false, commands).expect("confirmation callback");
            callback(Some(&answering), Some(answer), PROMPT_KEY_NOT_HANDLED);
            assert_eq!(list.upgrade().is_some(), answer == c"y");
            runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
            assert_eq!(list.upgrade().is_some(), answer == c"y");
            drop(answering);
            assert!(list.upgrade().is_none());
        }
    }
}
