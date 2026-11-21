use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use crate::cmd::parse::{cmd_parse_from_arguments, cmd_parse_from_string};
use crate::shared::command::{CMD_AFTERHOOK, CMD_FIND_PANE, cmd, cmd_entry, cmd_entry_flag};
use std::ffi::CStr;
use tiri_core::arguments::{
    ARGS_PARSE_COMMANDS_OR_STRING, ArgsParseError, args, args_count, args_get, args_has,
    args_parse, args_parse_type, args_string, args_value,
};
use tiri_core::bindings::key_bindings_add;
use tiri_core::format::bytes::write_cstr;
use tiri_core::key_string::key_string_parse_cstr;
use tiri_core::shared::abi::{u_char, u_int};
use tiri_core::shared::client::ClientWeak;
use tiri_core::shared::key::{KEYC_NONE, KEYC_UNKNOWN, key_code};
pub static cmd_bind_key_entry: cmd_entry = {
    cmd_entry {
        name: c"bind-key",
        alias: Some(c"bind"),
        args: args_parse {
            template: c"nrN:T:",
            lower: 1 as ::core::ffi::c_int,
            upper: -(1 as ::core::ffi::c_int),
            cb: Some(cmd_bind_key_args_parse),
        },
        usage: c"[-nr] [-T key-table] [-N note] key [command [argument ...]]",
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
        exec: Some(|cmd, _, client, _, _, _, _| Box::pin(cmd_bind_key_exec(cmd, client))),
    }
};
fn cmd_bind_key_args_parse(_args: &args, _idx: u_int) -> Result<args_parse_type, ArgsParseError> {
    Ok(ARGS_PARSE_COMMANDS_OR_STRING)
}
async fn cmd_bind_key_exec(self_0: &cmd, execution_client: &ClientWeak) -> ExecOutcome {
    let pr;
    let args = cmd_get_args(self_0);
    let mut key: key_code = 0;
    let mut tablename: &CStr = c"";
    let mut note: Option<&CStr> = args_get(args, 'N' as i32 as u_char);
    let mut repeat: ::core::ffi::c_int = 0;
    let mut count: u_int = args_count(args);
    key = key_string_parse_cstr(args_string(args, 0 as u_int).expect("argument is present"))
        .unwrap_or(KEYC_UNKNOWN);
    if key == KEYC_NONE as ::core::ffi::c_ulong as key_code
        || key == KEYC_UNKNOWN as ::core::ffi::c_ulong as key_code
    {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"unknown key: ")?;
            write_cstr(out, args_string(args, 0 as u_int))
        });
        return ExecOutcome::err();
    }
    if args_has(args, 'T' as i32 as u_char) != 0 {
        tablename = args_get(args, 'T' as i32 as u_char).expect("-T has a value");
    } else if args_has(args, 'n' as i32 as u_char) != 0 {
        tablename = c"root";
    } else {
        tablename = c"prefix";
    }
    repeat = args_has(args, 'r' as i32 as u_char);
    if count == 1 as u_int {
        key_bindings_add(tablename, key, note, repeat, None);
        return ExecOutcome::ok();
    }
    if count == 2 {
        if let Some(commands) = (&args.values)[1].as_commands() {
            key_bindings_add(tablename, key, note, repeat, Some(commands.clone()));
            return ExecOutcome::ok();
        }
    }
    if count == 2 as u_int {
        pr = cmd_parse_from_string(
            args_string(args, 1 as u_int).expect("argument is present"),
            None,
        );
    } else {
        let values: Vec<_> = args.values[1..]
            .iter()
            .map(args_value::as_parse_value)
            .collect();
        pr = cmd_parse_from_arguments(&values, None);
    }
    let commands = match pr {
        Ok(commands) => commands,
        Err(error) => {
            invocation::error(self_0, execution_client, |out| {
                write_cstr(out, error.as_c_str())
            });
            return ExecOutcome::err();
        }
    };
    key_bindings_add(tablename, key, note, repeat, Some(commands));
    ExecOutcome::ok()
}
