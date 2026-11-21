use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use crate::shared::command::{
    CMD_AFTERHOOK, CMD_FIND_CANFAIL, CMD_FIND_PANE, CMD_FIND_SESSION, cmd, cmd_entry,
    cmd_entry_flag,
};
use std::ffi::{CStr, CString};
use tiri_core::actions::Target;
use tiri_core::arguments::{args_get, args_has, args_parse, args_string};
use tiri_core::environ::{environ_find, environ_iter};
use tiri_core::format::bytes::write_cstr;
use tiri_core::session::Session;
use tiri_core::shared::abi::{u_char, u_int};
use tiri_core::shared::client::ClientWeak;
use tiri_core::shared::environment::{ENVIRON_HIDDEN, environ, environ_entry};
use tiri_core::tmux::global_environ;
pub static cmd_show_environment_entry: cmd_entry = {
    cmd_entry {
        name: c"show-environment",
        alias: Some(c"showenv"),
        args: args_parse {
            template: c"hgst:",
            lower: 0 as ::core::ffi::c_int,
            upper: 1 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-hgs] [-t target-session] [variable]",
        source: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        target: cmd_entry_flag {
            flag: b't',
            type_0: CMD_FIND_SESSION,
            flags: CMD_FIND_CANFAIL,
        },
        flags: CMD_AFTERHOOK,
        exec: Some(|cmd, _, client, _, target, _, _| {
            Box::pin(cmd_show_environment_exec(cmd, client, target))
        }),
    }
};
fn cmd_show_environment_escape(value: &CStr) -> CString {
    let value = value.to_bytes();
    let mut escaped = Vec::with_capacity(value.len().saturating_mul(2));
    for &byte in value {
        if matches!(byte, b'$' | b'`' | b'"' | b'\\') {
            escaped.push(b'\\');
        }
        escaped.push(byte);
    }
    CString::new(escaped).expect("environment value was truncated at its first NUL")
}
fn cmd_show_environment_print(
    self_0: &cmd,
    execution_client: &ClientWeak,
    envent: &environ_entry,
) {
    let args = cmd_get_args(self_0);
    if args_has(args, 'h' as i32 as u_char) == 0 && envent.flags & ENVIRON_HIDDEN != 0 {
        return;
    }
    if args_has(args, 'h' as i32 as u_char) != 0 && !envent.flags & ENVIRON_HIDDEN != 0 {
        return;
    }
    if args_has(args, 's' as i32 as u_char) == 0 {
        if let Some(value) = envent.value.as_deref() {
            invocation::print(execution_client, |out| {
                out.write_all(envent.name.as_bytes())?;
                out.write_all(b"=")?;
                out.write_all(value.to_bytes())
            });
        } else {
            invocation::print(execution_client, |out| {
                out.write_all(b"-")?;
                out.write_all(envent.name.as_bytes())
            });
        }
        return;
    }
    if let Some(value) = envent.value.as_deref() {
        let escaped = cmd_show_environment_escape(value);
        invocation::print(execution_client, |out| {
            out.write_all(envent.name.as_bytes())?;
            out.write_all(b"=\"")?;
            out.write_all(escaped.as_bytes())?;
            out.write_all(b"\"; export ")?;
            out.write_all(envent.name.as_bytes())?;
            out.write_all(b";")
        });
    } else {
        invocation::print(execution_client, |out| {
            out.write_all(b"unset ")?;
            out.write_all(envent.name.as_bytes())?;
            out.write_all(b";")
        });
    };
}
async fn cmd_show_environment_exec(
    self_0: &cmd,
    execution_client: &ClientWeak,
    command_target: &Target,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let target = command_target.clone();

    let mut envent: Option<&environ_entry> = None;
    let mut name: Option<&CStr> = args_string(args, 0 as u_int);
    let tflag = args_get(args, 't' as i32 as u_char);
    if tflag.is_some() && target.session_handle().is_none() {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"no such session: ")?;
            write_cstr(out, tflag)
        });
        return ExecOutcome::err();
    }
    let env: environ = if args_has(args, 'g' as i32 as u_char) != 0 {
        global_environ(Clone::clone)
    } else {
        if target.session_handle().is_none() {
            if tflag.is_some() {
                invocation::error(self_0, execution_client, |out| {
                    out.write_all(b"no such session: ")?;
                    write_cstr(out, tflag)
                });
            } else {
                invocation::error(self_0, execution_client, |out| {
                    out.write_all(b"no current session")
                });
            }
            return ExecOutcome::err();
        }
        let session = target.session_handle().expect("target session");
        session
            .with_environment_mut(|env| env.clone())
            .expect("environment")
    };
    if let Some(name) = name {
        envent = environ_find(&env, name);
        if envent.is_none() {
            invocation::error(self_0, execution_client, |out| {
                out.write_all(b"unknown variable: ")?;
                write_cstr(out, name)
            });
            return ExecOutcome::err();
        }
        cmd_show_environment_print(self_0, execution_client, envent.unwrap());
        return ExecOutcome::ok();
    }
    for entry in environ_iter(&env) {
        let envent = entry;
        cmd_show_environment_print(self_0, execution_client, envent);
    }
    ExecOutcome::ok()
}

#[cfg(test)]
mod tests {
    use super::cmd_show_environment_escape;

    #[test]
    fn escape_preserves_non_utf8_bytes_and_stops_at_first_nul() {
        let mut value = b"\xff$`\"\\\0ignored".to_vec();
        let mut env = tiri_core::environ::environ_create();
        env.set_cstr(
            c"",
            0,
            std::ffi::CStr::from_bytes_until_nul(&value).unwrap(),
        );
        let entry = env.find(c"").unwrap();
        let escaped = cmd_show_environment_escape(entry.value.as_deref().unwrap());
        assert_eq!(escaped.as_bytes(), b"\xff\\$\\`\\\"\\\\");
    }
}
