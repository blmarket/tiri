use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use crate::shared::command::{CMD_AFTERHOOK, CMD_FIND_PANE, cmd, cmd_entry, cmd_entry_flag};
use std::ffi::CStr;
use tiri_core::arguments::{args_get, args_has, args_parse, args_string};
use tiri_core::bindings::{key_bindings_get_table, key_bindings_remove, key_bindings_remove_table};
use tiri_core::format::bytes::write_cstr;
use tiri_core::key_string::key_string_parse_cstr;
use tiri_core::shared::abi::{u_char, u_int};
use tiri_core::shared::client::ClientWeak;
use tiri_core::shared::key::{KEYC_NONE, KEYC_UNKNOWN, key_code};
pub static cmd_unbind_key_entry: cmd_entry = {
    cmd_entry {
        name: c"unbind-key",
        alias: Some(c"unbind"),
        args: args_parse {
            template: c"anqT:",
            lower: 0 as ::core::ffi::c_int,
            upper: 1 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-anq] [-T key-table] key",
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
        exec: Some(|cmd, _, client, _, _, _, _| Box::pin(cmd_unbind_key_exec(cmd, client))),
    }
};
async fn cmd_unbind_key_exec(self_0: &cmd, execution_client: &ClientWeak) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let mut key: key_code = 0;
    let mut tablename: &CStr = c"";
    let mut keystr: Option<&CStr> = args_string(args, 0 as u_int);
    let mut quiet: ::core::ffi::c_int = args_has(args, 'q' as i32 as u_char);
    if args_has(args, 'a' as i32 as u_char) != 0 {
        if keystr.is_some() {
            if quiet == 0 {
                invocation::error(self_0, execution_client, |out| {
                    out.write_all(b"key given with -a")
                });
            }
            return ExecOutcome::err();
        }
        tablename = match args_get(args, 'T' as i32 as u_char) {
            Some(tablename) => tablename,
            None if args_has(args, 'n' as i32 as u_char) != 0 => c"root",
            None => c"prefix",
        };
        if key_bindings_get_table(tablename, 0 as ::core::ffi::c_int).is_none() {
            if quiet == 0 {
                invocation::error(self_0, execution_client, |out| {
                    out.write_all(b"table ")?;
                    write_cstr(out, tablename)?;
                    out.write_all(b" doesn't exist")
                });
            }
            return ExecOutcome::err();
        }
        key_bindings_remove_table(tablename);
        return ExecOutcome::ok();
    }
    let Some(keystr) = keystr else {
        if quiet == 0 {
            invocation::error(self_0, execution_client, |out| {
                out.write_all(b"missing key")
            });
        }
        return ExecOutcome::err();
    };
    key = key_string_parse_cstr(keystr).unwrap_or(KEYC_UNKNOWN);
    if key == KEYC_NONE as ::core::ffi::c_ulong as key_code
        || key == KEYC_UNKNOWN as ::core::ffi::c_ulong as key_code
    {
        if quiet == 0 {
            invocation::error(self_0, execution_client, |out| {
                out.write_all(b"unknown key: ")?;
                write_cstr(out, keystr)
            });
        }
        return ExecOutcome::err();
    }
    if args_has(args, 'T' as i32 as u_char) != 0 {
        tablename = args_get(args, 'T' as i32 as u_char).expect("-T has a value");
        if key_bindings_get_table(tablename, 0 as ::core::ffi::c_int).is_none() {
            if quiet == 0 {
                invocation::error(self_0, execution_client, |out| {
                    out.write_all(b"table ")?;
                    write_cstr(out, tablename)?;
                    out.write_all(b" doesn't exist")
                });
            }
            return ExecOutcome::err();
        }
    } else if args_has(args, 'n' as i32 as u_char) != 0 {
        tablename = c"root";
    } else {
        tablename = c"prefix";
    }
    key_bindings_remove(tablename, key);
    ExecOutcome::ok()
}
