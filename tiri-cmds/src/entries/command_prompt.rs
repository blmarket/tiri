use crate::arguments::{
    args_command_state, args_make_commands, args_make_commands_get_command_cstring,
    args_make_commands_prepare,
};
use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{ExecOutcome, Invocation};
use crate::shared::command::CMD_CLIENT_TFLAG;
use crate::shared::command::CMD_FIND_PANE;
use crate::shared::command::{cmd, cmd_entry, cmd_entry_flag, cmd_list};
use std::cell::RefCell;
use std::ffi::{CStr, CString};
use std::future::Future;
use std::pin::Pin;
use std::rc::{Rc, Weak};
use tiri_core::actions::Context;
use tiri_core::arguments::{
    ARGS_PARSE_COMMANDS_OR_STRING, ArgsParseError, args, args_count, args_get, args_has,
    args_parse, args_parse_type,
};
use tiri_core::format::bytes::write_cstr;
use tiri_core::prompt::prompt_type;
use tiri_core::reactor::enqueue;
use tiri_core::server_client::Client as _;
use tiri_core::shared::abi::{u_char, u_int};
use tiri_core::shared::client::ClientRef;
use tiri_core::shared::pane::window_pane;
use tiri_core::shared::prompt::{
    PROMPT_BSPACE_EXIT, PROMPT_CLOSE, PROMPT_CONTINUE, PROMPT_INCREMENTAL, PROMPT_ISPANE,
    PROMPT_KEY, PROMPT_NOFREEZE, PROMPT_NUMERIC, PROMPT_SINGLE,
};
use tiri_core::shared::prompt::{
    PROMPT_KEY_CLOSE, PROMPT_KEY_MOVE, PROMPT_TYPE_COMMAND, PROMPT_TYPE_INVALID,
};
use tiri_core::status::{status_prompt_set, status_prompt_update};
use tiri_core::text::action_helpers::append_argv as cmd_append_argv;
use tiri_core::window_pane::WindowPane as _;

pub struct cmd_command_prompt_prompt {
    pub input: Option<CString>,
    pub prompt: CString,
}

fn cmd_command_prompt_rows(
    prompts: &[u8],
    inputs: Option<&[u8]>,
    literal: bool,
    space: bool,
) -> Vec<cmd_command_prompt_prompt> {
    if literal {
        return vec![cmd_command_prompt_prompt {
            prompt: CString::new(prompts).expect("prompt has no embedded NUL"),
            input: inputs.map(|s| CString::new(s).expect("input has no embedded NUL")),
        }];
    }

    let mut input_parts = inputs.map(|s| s.split(|&byte| byte == b','));
    prompts
        .split(|&byte| byte == b',')
        .map(|part| {
            let mut prompt = part.to_vec();
            if space {
                prompt.push(b' ');
            }
            let input = input_parts.as_mut().and_then(Iterator::next).unwrap_or(b"");
            cmd_command_prompt_prompt {
                prompt: CString::new(prompt).expect("prompt has no embedded NUL"),
                input: Some(CString::new(input).expect("input has no embedded NUL")),
            }
        })
        .collect()
}

pub static cmd_command_prompt_entry: cmd_entry = {
    cmd_entry {
        name: c"command-prompt",
        alias: None,
        args: args_parse {
            template: c"1CbeFiklI:NPp:t:T:",
            lower: 0 as ::core::ffi::c_int,
            upper: 1 as ::core::ffi::c_int,
            cb: Some(cmd_command_prompt_args_parse),
        },
        usage:
            c"[-1CbeFiklNP] [-I inputs] [-p prompts] [-t target-client] [-T prompt-type] [template]",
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
        exec: Some(cmd_command_prompt_exec),
    }
};

fn cmd_command_prompt_args_parse(
    _args: &args,
    _idx: u_int,
) -> Result<args_parse_type, ArgsParseError> {
    Ok(ARGS_PARSE_COMMANDS_OR_STRING)
}

fn cmd_command_prompt_exec<'a, 'ctx>(
    self_0: &'a cmd,
    inv: &'a mut Invocation<'ctx>,
) -> Pin<Box<dyn Future<Output = ExecOutcome> + 'a>> {
    Box::pin(async move {
        let args = cmd_get_args(self_0);
        let tc_owner = inv.target_client();
        let mut prompt_bytes = Vec::<u8>::new();
        let wp = inv.target().pane_handle();
        let count: u_int = args_count(args);
        let mut wait: ::core::ffi::c_int =
            (args_has(args, 'b' as i32 as u_char) == 0) as ::core::ffi::c_int;
        let mut space: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
        let pane: ::core::ffi::c_int = args_has(args, 'P' as i32 as u_char);
        if pane != 0 {
            if wp.is_none() || wp.as_ref().is_some_and(|pane| pane.has_prompt()) {
                return ExecOutcome::ok();
            }
        } else if tc_owner
            .as_ref()
            .expect("live client")
            .prompt_observer()
            .is_alive()
        {
            return ExecOutcome::ok();
        }
        if args_has(args, 'i' as i32 as u_char) != 0 {
            wait = 0 as ::core::ffi::c_int;
        }
        let prompt_pane = if pane != 0 {
            wp.as_ref().map(Rc::downgrade)
        } else {
            None
        };
        let state =
            args_make_commands_prepare(self_0, inv, 0, Some(c"%1"), wait, args_has(args, b'F'));
        let literal = args_has(args, 'l' as i32 as u_char) != 0;
        if let Some(s) = args_get(args, 'p' as i32 as u_char) {
            prompt_bytes.extend_from_slice(s.to_bytes());
        } else if count != 0 as u_int {
            let command = args_make_commands_get_command_cstring(&state);
            prompt_bytes.push(b'(');
            prompt_bytes.extend_from_slice(command.as_bytes());
            prompt_bytes.push(b')');
        } else {
            prompt_bytes.push(b':');
            space = 0;
        }
        let input_bytes = args_get(args, 'I' as i32 as u_char).map(CStr::to_bytes);
        let prompts = cmd_command_prompt_rows(&prompt_bytes, input_bytes, literal, space != 0);
        let prompt_type = if let Some(type_0) = args_get(args, 'T' as i32 as u_char) {
            let kind = prompt_type(type_0);
            if kind as ::core::ffi::c_uint
                == PROMPT_TYPE_INVALID as ::core::ffi::c_int as ::core::ffi::c_uint
            {
                inv.error(|out| {
                    out.write_all(b"unknown type: ")?;
                    write_cstr(out, type_0)
                });
                return ExecOutcome::err();
            }
            kind
        } else {
            PROMPT_TYPE_COMMAND
        };
        let mut flags = 0;
        if args_has(args, '1' as i32 as u_char) != 0 {
            flags |= PROMPT_SINGLE;
        } else if args_has(args, 'N' as i32 as u_char) != 0 {
            flags |= PROMPT_NUMERIC;
        } else if args_has(args, 'i' as i32 as u_char) != 0 {
            flags |= PROMPT_INCREMENTAL;
        } else if args_has(args, 'k' as i32 as u_char) != 0 {
            flags |= PROMPT_KEY;
        } else if args_has(args, 'e' as i32 as u_char) != 0 {
            flags |= PROMPT_BSPACE_EXIT;
        }
        if args_has(args, 'C' as i32 as u_char) != 0 {
            flags |= PROMPT_NOFREEZE;
        }
        if pane != 0 {
            flags |= PROMPT_ISPANE;
        }
        let (prompt, input) = (prompts[0].prompt.clone(), prompts[0].input.clone());
        let (resume, answered) = if wait != 0 {
            let (tx, rx) = tiri_core::tiri_rt::oneshot::channel();
            (Some(tx), Some(rx))
        } else {
            (None, None)
        };
        let target = inv.target().clone();
        let inputcb = cmd_command_prompt_callback(state, prompts, flags, prompt_pane, resume);
        if pane != 0 {
            wp.as_ref().expect("prompt target pane").set_prompt(
                tc_owner.as_ref(),
                Some(&target),
                &prompt,
                input.as_deref(),
                inputcb,
                None,
                flags,
                prompt_type,
            );
        } else {
            status_prompt_set(
                tc_owner.as_ref().expect("live client"),
                Some(&target),
                &prompt,
                input.as_deref(),
                inputcb,
                None,
                flags,
                prompt_type,
            );
        }
        drop(wp);
        drop(tc_owner);
        drop(target);
        let Some(answered) = answered else {
            return ExecOutcome::ok();
        };
        inv.suspend(self_0);
        let Some(cmdlist) = answered.await else {
            return ExecOutcome::ok();
        };
        ExecOutcome::commands(cmdlist)
    })
}

fn cmd_command_prompt_callback(
    mut state: Box<args_command_state>,
    prompts: Vec<cmd_command_prompt_prompt>,
    flags: i32,
    pane: Option<Weak<RefCell<window_pane>>>,
    mut resume: Option<tiri_core::tiri_rt::oneshot::Sender<Rc<cmd_list>>>,
) -> tiri_core::shared::status::status_prompt_input_cb {
    let mut current = 0;
    let mut argv = Vec::new();
    Some(Box::new(move |client, text, key| {
        let Some(text) = text.filter(|_| key != PROMPT_KEY_MOVE) else {
            drop(resume.take());
            return PROMPT_CLOSE;
        };
        let incremental = flags & PROMPT_INCREMENTAL != 0;
        if key == PROMPT_KEY_CLOSE && incremental {
            drop(resume.take());
            return PROMPT_CLOSE;
        }
        let mut preview_args;
        let arguments = if key == PROMPT_KEY_CLOSE {
            cmd_append_argv(&mut argv, text);
            current += 1;
            if let Some(row) = prompts.get(current) {
                if let Some(pane) = pane.as_ref() {
                    let Some(pane) = Rc::<RefCell<window_pane>>::from_observer(pane) else {
                        return PROMPT_CLOSE;
                    };
                    pane.update_prompt(&row.prompt, row.input.as_deref());
                } else {
                    status_prompt_update(
                        client.expect("live client"),
                        &row.prompt,
                        row.input.as_deref(),
                    );
                }
                return PROMPT_CONTINUE;
            }
            &argv
        } else {
            preview_args = argv.clone();
            cmd_append_argv(&mut preview_args, text);
            &preview_args
        };
        match args_make_commands(&mut state, arguments) {
            Err(error) => {
                let err_msg = error.expect("command error");
                let client_for_err = client.cloned();
                enqueue(client, async move {
                    ClientRef::report_error(client_for_err.as_ref(), None, |out| {
                        write_cstr(out, err_msg.as_c_str())
                    });
                });
            }
            Ok(cmdlist) => match resume.take() {
                Some(resume) => {
                    let _ = resume.send(cmdlist);
                }
                None => {
                    let client_weak = client.map_or_else(Weak::new, Rc::downgrade);
                    crate::cmd::run::spawn(
                        client,
                        cmdlist,
                        Context::new(client_weak, None, None, 0),
                    );
                }
            },
        }
        if incremental {
            PROMPT_CONTINUE
        } else {
            drop(resume.take());
            PROMPT_CLOSE
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::cmd_command_prompt_rows;

    #[test]
    fn split_prompts_keep_empty_fields_and_fill_missing_inputs() {
        let rows = cmd_command_prompt_rows(b"first,,last,", Some(b"one,,three"), false, true);
        let prompts: Vec<_> = rows.iter().map(|row| row.prompt.to_bytes()).collect();
        let inputs: Vec<_> = rows
            .iter()
            .map(|row| row.input.as_ref().unwrap().to_bytes())
            .collect();
        assert_eq!(prompts, [b"first ".as_slice(), b" ", b"last ", b" "]);
        assert_eq!(inputs, [b"one".as_slice(), b"", b"three", b""]);
    }

    #[test]
    fn literal_prompt_keeps_commas_and_null_input() {
        let rows = cmd_command_prompt_rows(b"first,second", None, true, true);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].prompt.to_bytes(), b"first,second");
        assert!(rows[0].input.is_none());

        let rows = cmd_command_prompt_rows(b":", Some(b""), true, false);
        assert_eq!(rows[0].prompt.to_bytes(), b":");
        assert!(rows[0].input.is_some());
        assert_eq!(rows[0].input.as_ref().unwrap().to_bytes(), b"");
    }
}
