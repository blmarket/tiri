use crate::cmd::invocation::{self, ExecOutcome};
use crate::cmd::{cmd_get_args, cmd_get_entry};
use crate::shared::command::{
    CMD_AFTERHOOK, CMD_FIND_CANFAIL, CMD_FIND_PANE, CMD_FIND_WINDOW, cmd, cmd_entry, cmd_entry_flag,
};
use std::ffi::{CStr, CString};
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::{
    ARGS_PARSE_COMMANDS_OR_STRING, ARGS_PARSE_STRING, ArgsParseError, args, args_count, args_get,
    args_has, args_parse, args_parse_type, args_string,
};
use tiri_core::events::events_fire;
use tiri_core::events_payload::{
    event_payload_create, event_payload_set_client, event_payload_set_int, event_payload_set_pane,
    event_payload_set_session, event_payload_set_target, event_payload_set_window,
};
use tiri_core::format::bytes::write_cstr;
use tiri_core::hooks::{hooks_add_event, hooks_monitor_add, hooks_monitor_remove, hooks_run};
use tiri_core::monitor::{MONITOR_NOTIFY_TRUE, MONITOR_SESSION, monitor_parse_owned};
use tiri_core::options::{
    OPTIONS_TABLE_IS_ARRAY, OPTIONS_TABLE_WINDOW, OptionMatchFailure, OptionsScope,
    options_match_owned, options_push_changes, options_scope_from_name,
};
use tiri_core::session::{Session, sessions};
use tiri_core::shared::abi::{u_char, u_int};
use tiri_core::shared::client::ClientWeak;
use tiri_core::shared::target::Target as cmd_find_state;
use tiri_core::shared::window::WindowRef;
use tiri_core::window::Window;
use tiri_core::window_pane::WindowPane;

pub static cmd_set_option_entry: cmd_entry = {
    cmd_entry {
        name: c"set-option",
        alias: Some(c"set"),
        args: args_parse {
            template: c"aFgopqst:uUw",
            lower: 1 as ::core::ffi::c_int,
            upper: 2 as ::core::ffi::c_int,
            cb: Some(cmd_set_option_args_parse),
        },
        usage: c"[-aFgopqsuUw] [-t target-pane] option [value]",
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
        flags: CMD_AFTERHOOK,
        exec: Some(|cmd, ctx, client, _, target, tc, _| {
            Box::pin(cmd_set_option_exec(cmd, ctx, client, target, tc))
        }),
    }
};

pub static cmd_set_window_option_entry: cmd_entry = {
    cmd_entry {
        name: c"set-window-option",
        alias: Some(c"setw"),
        args: args_parse {
            template: c"aFgoqt:u",
            lower: 1 as ::core::ffi::c_int,
            upper: 2 as ::core::ffi::c_int,
            cb: Some(cmd_set_option_args_parse),
        },
        usage: c"[-aFgoqu] [-t target-window] option [value]",
        source: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        target: cmd_entry_flag {
            flag: b't',
            type_0: CMD_FIND_WINDOW,
            flags: CMD_FIND_CANFAIL,
        },
        flags: CMD_AFTERHOOK,
        exec: Some(|cmd, ctx, client, _, target, tc, _| {
            Box::pin(cmd_set_option_exec(cmd, ctx, client, target, tc))
        }),
    }
};

pub static cmd_set_hook_entry: cmd_entry = {
    cmd_entry {
        name: c"set-hook",
        alias: None,
        args: args_parse {
            template: c"agpERTt:uB:w",
            lower: 0 as ::core::ffi::c_int,
            upper: 2 as ::core::ffi::c_int,
            cb: Some(cmd_set_option_args_parse),
        },
        usage: c"[-agpERTuw] [-B name:what:format] [-t target-pane] [hook] [command]",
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
        flags: CMD_AFTERHOOK,
        exec: Some(|cmd, ctx, client, _, target, tc, _| {
            Box::pin(cmd_set_option_exec(cmd, ctx, client, target, tc))
        }),
    }
};

fn cmd_set_option_args_parse(args: &args, idx: u_int) -> Result<args_parse_type, ArgsParseError> {
    if args_has(args, 'B' as i32 as u_char) != 0 {
        return Ok(ARGS_PARSE_COMMANDS_OR_STRING);
    }
    if idx == 1 as u_int {
        return Ok(ARGS_PARSE_COMMANDS_OR_STRING);
    }
    Ok(ARGS_PARSE_STRING)
}

fn cmd_set_hook_event_exec(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &ClientWeak,
    command_target: &Target,
    target_client: &ClientWeak,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let target = command_target;
    if args_count(args) == 0 as u_int {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"missing argument")
        });
        return ExecOutcome::err();
    }
    if args_count(args) != 1 as u_int {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"too many arguments")
        });
        return ExecOutcome::err();
    }
    let argument = invocation::format_single(
        self_0,
        cmd_ctx,
        execution_client,
        target_client,
        command_target,
        args_string(args, 0 as u_int).unwrap_or(c""),
    );
    if argument.as_bytes().first() != Some(&b'@') {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"event name must start with @")
        });
        return ExecOutcome::err();
    }
    let mut ep = event_payload_create();
    event_payload_set_target(&mut ep, target);
    if let Some(c) = execution_client.upgrade() {
        event_payload_set_client(&mut ep, c);
    }
    if let Some(session) = target.session_handle() {
        event_payload_set_session(&mut ep, c"session", session);
    }
    if let Some(window) = target.window_handle() {
        event_payload_set_window(&mut ep, c"window", WindowRef::clone(&window));
    }
    if target.winlink_handle().is_alive() {
        event_payload_set_int(
            &mut ep,
            c"window_index",
            (target.winlink_handle())
                .try_borrow()
                .expect("live winlink")
                .idx,
        );
    } else if target.idx != -(1 as ::core::ffi::c_int) {
        event_payload_set_int(&mut ep, c"window_index", target.idx);
    }
    if let Some(pane) = target.pane_handle() {
        event_payload_set_pane(&mut ep, c"pane", pane);
    }
    events_fire(&argument, ep);
    ExecOutcome::ok()
}

fn cmd_set_hook_monitor_exec(
    command_ref: &cmd,
    cmd_ctx: &Context,
    execution_client: &ClientWeak,
    command_target: &Target,
    target_client: &ClientWeak,
    args: &args,
    window: i32,
) -> ExecOutcome {
    let mut target_state = command_target.clone();
    let target = &mut target_state;
    if args_count(args) > 1 {
        invocation::error(command_ref, execution_client, |out| {
            out.write_all(b"too many arguments")
        });
        return ExecOutcome::err();
    }
    let argument = args_get(args, b'B').expect("monitor argument").to_owned();
    let unsubscribe = args_has(args, b'u') != 0;
    let parsed = monitor_parse_owned(&argument);
    let (name, kind, id, format) = if unsubscribe {
        match parsed {
            Some(parsed) => (parsed.name, parsed.type_0, parsed.id, None),
            None => (argument.clone(), MONITOR_SESSION, 0, None),
        }
    } else {
        let Some(parsed) = parsed else {
            invocation::error(command_ref, execution_client, |out| {
                out.write_all(b"invalid subscription: ")?;
                write_cstr(out, &*argument)
            });
            return ExecOutcome::err();
        };
        (parsed.name, parsed.type_0, parsed.id, Some(parsed.format))
    };
    if !name.as_bytes().starts_with(b"@") {
        invocation::error(command_ref, execution_client, |out| {
            out.write_all(b"monitor hook name must start with @")
        });
        return ExecOutcome::err();
    }
    let selected = match options_scope_from_name(args, window, &name, target) {
        Ok((_, selected)) => selected,
        Err(cause) => return set_option_error(command_ref, execution_client, &cause),
    };
    let mut fs = cmd_find_state::default();
    fs.copy_from(target);
    if unsubscribe {
        hooks_monitor_remove(&selected, &name);
        return ExecOutcome::ok();
    }
    if args_count(args) != 0 {
        let mut value = args_string(args, 0).expect("monitor command").to_owned();
        if args_has(args, b'F') != 0 {
            value = invocation::format_single(
                command_ref,
                cmd_ctx,
                execution_client,
                target_client,
                command_target,
                &value,
            );
        }
        let exists = selected.with_entry(&name, |_| ()).is_some();
        if args_has(args, b'o') == 0 || !exists {
            selected
                .set_from_string(None, &name, Some(&value), args_has(args, b'a') != 0)
                .expect("monitor name is a user string option");
            options_push_changes(&name);
        }
    }
    let session = if selected.is_global() {
        None
    } else {
        target.session_handle()
    };
    let flags = if args_has(args, b'T') != 0 {
        MONITOR_NOTIFY_TRUE
    } else {
        0
    };
    hooks_monitor_add(
        &selected,
        &name,
        kind,
        id,
        format.as_deref().expect("monitor format"),
        flags,
        &fs,
        session.as_ref(),
    );
    if let Some(session) = session {
        (session).release(c"set-hook monitor");
    }
    ExecOutcome::ok()
}

fn set_option_error(command_ref: &cmd, execution_client: &ClientWeak, cause: &CStr) -> ExecOutcome {
    invocation::error(command_ref, execution_client, |out| {
        write_cstr(out, &*cause)
    });
    ExecOutcome::err()
}

fn unset_window_panes(
    target: &cmd_find_state,
    name: &CStr,
    array_key: Option<&CStr>,
) -> Result<(), CString> {
    let Some(window) = target.window_handle() else {
        return Ok(());
    };
    let mut next = window.step_pane(None, false).upgrade();
    drop(window);
    while let Some(pane) = next.take() {
        let scope = OptionsScope::Pane(std::rc::Rc::downgrade(&pane));
        let result = scope.remove_or_default(name, array_key);
        if result.is_ok() {
            if let Some(parent) = pane.window_observer().upgrade() {
                next = parent
                    .step_pane(Some(&std::rc::Rc::downgrade(&pane)), false)
                    .upgrade();
                drop(parent);
            }
        }
        drop(pane);
        result?;
    }
    Ok(())
}

async fn cmd_set_option_exec(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &ClientWeak,
    command_target: &Target,
    target_client: &ClientWeak,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let mut target_state = command_target.clone();
    let target = &mut target_state;
    let window = std::ptr::eq(cmd_get_entry(self_0), &cmd_set_window_option_entry) as i32;
    let set_hook = std::ptr::eq(cmd_get_entry(self_0), &cmd_set_hook_entry);
    if set_hook && args_has(args, b'E') != 0 {
        return cmd_set_hook_event_exec(
            self_0,
            cmd_ctx,
            execution_client,
            command_target,
            target_client,
        );
    }
    if set_hook && args_has(args, b'B') != 0 {
        return cmd_set_hook_monitor_exec(
            self_0,
            cmd_ctx,
            execution_client,
            command_target,
            target_client,
            args,
            window,
        );
    }
    if args_count(args) == 0 {
        return set_option_error(self_0, execution_client, c"missing argument");
    }
    let argument = invocation::format_single(
        self_0,
        cmd_ctx,
        execution_client,
        target_client,
        command_target,
        args_string(args, 0).unwrap_or(c""),
    );
    if set_hook && args_has(args, b'R') != 0 {
        let event = invocation::event(cmd_ctx);
        let tasks = hooks_run(target, cmd_ctx.client.clone(), &event, &argument);
        if tasks.is_empty() {
            return ExecOutcome::ok();
        }
        return ExecOutcome::tail(move |ctx| {
            Box::pin(async move {
                for (program, mut hook_ctx) in tasks {
                    hook_ctx.flags |= ctx.flags & tiri_core::actions::GLOBAL_HOOK_CONTEXT;
                    let _ = crate::cmd::run::run(program, hook_ctx).await;
                }
            })
        });
    }
    let parsed = match options_match_owned(&argument) {
        Ok(parsed) => parsed,
        Err(failure) => {
            if args_has(args, b'q') != 0 {
                return ExecOutcome::ok();
            }
            let ambiguous = match failure {
                OptionMatchFailure::Ambiguous => true,
                OptionMatchFailure::Parse => !sessions::is_empty(),
                _ => false,
            };
            invocation::error(self_0, execution_client, |out| {
                out.write_all(if ambiguous {
                    b"ambiguous option: "
                } else {
                    b"invalid option: "
                })?;
                write_cstr(out, &*argument)
            });
            return ExecOutcome::err();
        }
    };
    let mut value = if args_count(args) < 2 {
        None
    } else {
        args_string(args, 1).map(CStr::to_owned)
    };
    if args_has(args, b'F') != 0 {
        if let Some(old) = value.as_ref() {
            value = Some(invocation::format_single(
                self_0,
                cmd_ctx,
                execution_client,
                target_client,
                command_target,
                old,
            ));
        }
    }
    let (scope, selected) = match options_scope_from_name(args, window, &parsed.name, target) {
        Ok(selected) => selected,
        Err(_) if args_has(args, b'q') != 0 => return ExecOutcome::ok(),
        Err(cause) => return set_option_error(self_0, execution_client, &cause),
    };
    let name = parsed.name.as_c_str();
    let array_key = parsed.array_key.as_deref();
    let user = name.to_bytes().starts_with(b"@");
    let definition = selected
        .resolve(name, false)
        .and_then(|source| source.with_entry(name, |entry| entry.tableentry)?);
    let array = definition.is_some_and(|definition| definition.flags & OPTIONS_TABLE_IS_ARRAY != 0);
    if array_key.is_some() && (user || !array) {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"not an array: ")?;
            write_cstr(out, &*argument)
        });
        return ExecOutcome::err();
    }
    if args_has(args, b'u') == 0 && args_has(args, b'o') != 0 {
        let already = selected
            .with_entry(name, |entry| {
                array_key.is_none_or(|key| {
                    entry
                        .value
                        .array()
                        .and_then(|array| array.get(key))
                        .is_some()
                })
            })
            .unwrap_or(false);
        if already {
            if args_has(args, b'q') != 0 {
                return ExecOutcome::ok();
            }
            invocation::error(self_0, execution_client, |out| {
                out.write_all(b"already set: ")?;
                write_cstr(out, &*argument)
            });
            return ExecOutcome::err();
        }
    }
    if args_has(args, b'U') != 0 && scope == OPTIONS_TABLE_WINDOW {
        if let Err(cause) = unset_window_panes(target, name, array_key) {
            return set_option_error(self_0, execution_client, &cause);
        }
    }
    let append = args_has(args, b'a') != 0;
    let result = if args_has(args, b'u') != 0 || args_has(args, b'U') != 0 {
        selected.remove_or_default(name, array_key)
    } else if user {
        selected
            .set_from_string(None, name, value.as_deref(), append)
            .map(|()| {
                if set_hook {
                    hooks_add_event(&*name);
                }
                true
            })
    } else if !array {
        let definition = definition.expect("built-in option definition");
        selected
            .set_from_string(
                Some(definition),
                definition.name.expect("built-in name"),
                value.as_deref(),
                append,
            )
            .map(|()| true)
    } else if let Some(value) = value.as_deref() {
        selected.ensure_array(definition.expect("array option definition"));
        if let Some(key) = array_key {
            selected
                .set_array_item(name, key, Some(value), append)
                .map(|()| true)
        } else {
            if !append {
                selected.clear_array(name);
            }
            selected.assign_array(name, value).map(|()| true)
        }
    } else {
        Err(c"empty value".to_owned())
    };
    match result {
        Err(cause) => set_option_error(self_0, execution_client, &cause),
        Ok(false) => ExecOutcome::ok(),
        Ok(true) => {
            options_push_changes(name);
            ExecOutcome::ok()
        }
    }
}
