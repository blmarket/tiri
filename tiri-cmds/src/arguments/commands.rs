//! Building command lists from command arguments.

use crate::cmd::parse::cmd_parse_from_string;
use crate::cmd::{cmd_get_args, cmd_get_source, cmd_list_copy, cmd_list_first, invocation};
use crate::shared::command::{cmd, cmd_list, cmd_parse_input};
use std::ffi::{CStr, CString};
use std::rc::Rc;
use tiri_core::format::bytes::write_cstr;
use tiri_core::log::{fatalx, log_bytes, log_cstr, log_debug};
use tiri_core::shared::abi::u_int;
use tiri_core::shared::client::ClientRef;
use tiri_core::text::action_helpers::{
    log_argv as cmd_log_argv, replace_template as cmd_template_replace_cstring,
};

/// Box-owned prepared command; retained model references have typed owners.
pub struct args_command_state {
    cmdlist: Option<Rc<cmd_list>>,
    client: Option<ClientRef>,
    cmd: Option<std::ffi::CString>,
    pi: cmd_parse_input,
    file: Option<std::ffi::CString>,
}

impl args_command_state {
    fn empty() -> Self {
        Self {
            cmdlist: None,
            client: None,
            cmd: Default::default(),
            pi: Default::default(),
            file: Default::default(),
        }
    }
}

pub fn args_make_commands_now(
    self_0: &cmd,
    cmd_ctx: &tiri_core::actions::Context,
    execution_client: &tiri_core::shared::client::ClientWeak,
    command_target: &tiri_core::actions::Target,
    target_client: &tiri_core::shared::client::ClientWeak,
    idx: u_int,
    expand: ::core::ffi::c_int,
) -> Option<Rc<cmd_list>> {
    let mut state = args_make_commands_prepare(
        self_0,
        cmd_ctx,
        execution_client,
        command_target,
        target_client,
        idx,
        None,
        0,
        expand,
    );
    match args_make_commands(&mut state, &Vec::new()) {
        Ok(commands) => Some(commands),
        Err(error) => {
            invocation::error(self_0, execution_client, |out| {
                write_cstr(out, error.as_deref())
            });
            None
        }
    }
}
pub fn args_make_commands_prepare(
    self_0: &cmd,
    cmd_ctx: &tiri_core::actions::Context,
    execution_client: &tiri_core::shared::client::ClientWeak,
    command_target: &tiri_core::actions::Target,
    target_client: &tiri_core::shared::client::ClientWeak,
    mut idx: u_int,
    default_command: Option<&'static CStr>,
    mut wait: ::core::ffi::c_int,
    mut expand: ::core::ffi::c_int,
) -> Box<args_command_state> {
    let target = command_target.clone();
    let tc_owner = target_client.upgrade();
    let args = cmd_get_args(self_0);
    let mut state = Box::new(args_command_state::empty());
    let values = &args.values;
    let command = if let Some(value) = values.get(idx as usize) {
        if let Some(commands) = value.as_commands() {
            let owner: Rc<dyn std::any::Any> = commands.clone();
            state.cmdlist = Some(owner.downcast::<cmd_list>().expect("command program"));
            return state;
        }
        value.as_string().expect("command string argument")
    } else {
        default_command.unwrap_or_else(|| fatalx(|out| out.write_all(b"argument out of range")))
    };
    if expand != 0 {
        state.cmd = Some(invocation::format_single(
            self_0,
            cmd_ctx,
            execution_client,
            target_client,
            command_target,
            command,
        ));
    } else {
        state.cmd = Some(command.to_owned());
    }

    log_debug(format_args!(
        "{}: {}",
        "args_make_commands_prepare",
        log_cstr(state.cmd.as_deref().unwrap_or(c"(null)"))
    ));
    if wait != 0 {
        state.pi.format = Some(invocation::format(self_0, cmd_ctx, execution_client));
    }
    let (source, line) = cmd_get_source(self_0);
    state.pi.line = line;
    if let Some(file) = source {
        state.file = Some(file.to_owned());
        state.pi.file = state.file.clone();
    }
    state.pi.c = tc_owner
        .as_ref()
        .map_or_else(std::rc::Weak::new, Rc::downgrade);
    state.client = tc_owner;
    state.pi.fs.copy_from(&target);
    state
}
pub fn args_make_commands(
    state: &mut args_command_state,
    argv: &Vec<CString>,
) -> Result<Rc<cmd_list>, Option<CString>> {
    let mut i: ::core::ffi::c_int = 0;
    if let Some(commands) = state.cmdlist.as_ref() {
        if argv.is_empty() {
            return Ok(Rc::clone(commands));
        }
        return Ok(Rc::new(cmd_list_copy(commands, argv)));
    }
    let mut cmd = state.cmd.as_ref().expect("prepared command text").clone();
    log_debug(format_args!(
        "{}: {}",
        "args_make_commands",
        log_bytes(cmd.as_bytes())
    ));
    cmd_log_argv(argv, c"args_make_commands");
    i = 0 as ::core::ffi::c_int;
    while (i as usize) < argv.len() {
        let next = cmd_template_replace_cstring(
            cmd.as_c_str(),
            argv[i as usize].as_c_str(),
            i + 1 as ::core::ffi::c_int,
        );
        log_debug(format_args!(
            "{}: %{} {}: {}",
            "args_make_commands",
            (i + 1 as ::core::ffi::c_int) as u32,
            log_bytes(argv[i as usize].as_bytes()),
            log_bytes(next.as_bytes())
        ));
        cmd = next;
        i += 1;
    }
    log_debug(format_args!(
        "{}: {}",
        "args_make_commands",
        log_bytes(cmd.as_bytes())
    ));
    let result = cmd_parse_from_string(cmd.as_c_str(), Some(&mut state.pi));
    drop(cmd);
    result.map_err(Some)
}
impl Drop for args_command_state {
    fn drop(&mut self) {
        drop(self.cmdlist.take());
        if let Some(client) = self.client.take() {
            drop(client);
        }
    }
}

pub fn args_make_commands_get_command_cstring(state: &args_command_state) -> CString {
    if let Some(commands) = state.cmdlist.as_ref() {
        let Some(first) = cmd_list_first(commands) else {
            return CString::new(Vec::new()).expect("empty command name has no NUL");
        };
        return first.entry.name.to_owned();
    }
    let command = state
        .cmd
        .as_ref()
        .expect("prepared command text")
        .as_bytes();
    let n = command
        .iter()
        .position(|byte| b" ,".contains(byte))
        .unwrap_or(command.len()) as ::core::ffi::c_int;
    let prefix = if n < 0 {
        command
    } else {
        &command[..n as usize]
    };
    CString::new(prefix).expect("command prefix has no NUL")
}
