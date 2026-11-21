use crate::cmd::invocation::{self, ExecOutcome};
use crate::cmd::{cmd_find, cmd_get_args, cmd_table};
use crate::shared::command::{
    CMD_AFTERHOOK, CMD_FIND_PANE, CMD_STARTSERVER, cmd, cmd_entry, cmd_entry_flag,
};
use std::ffi::CStr;
use tiri_core::actions::Context;
use tiri_core::arguments::{args_get, args_parse, args_string};
use tiri_core::format::bytes::write_cstr;
use tiri_core::format::{format_add, format_create, format_defaults, format_expand_cstring};
use tiri_core::shared::abi::{u_char, u_int};
use tiri_core::shared::client::ClientWeak;
use tiri_core::shared::format::{FORMAT_NONE, format_tree};

pub const LIST_COMMANDS_TEMPLATE: &std::ffi::CStr =
    c"#{command_list_name}#{?command_list_alias, (#{command_list_alias}),} #{command_list_usage}";
pub static cmd_list_commands_entry: cmd_entry = {
    cmd_entry {
        name: c"list-commands",
        alias: Some(c"lscm"),
        args: args_parse {
            template: c"F:",
            lower: 0 as ::core::ffi::c_int,
            upper: 1 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-F format] [command]",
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
        flags: CMD_STARTSERVER | CMD_AFTERHOOK,
        exec: Some(|cmd, ctx, client, _, _, _, _| Box::pin(cmd_list_commands(cmd, ctx, client))),
    }
};
fn cmd_list_single_command(
    entry: &cmd_entry,
    ft: &mut format_tree,
    template: &CStr,
    execution_client: &ClientWeak,
) {
    format_add(ft, c"command_list_name", |out| {
        write_cstr(out, &*entry.name)
    });
    format_add(ft, c"command_list_alias", |out| {
        write_cstr(out, entry.alias.unwrap_or(c""))
    });
    format_add(ft, c"command_list_usage", |out| {
        write_cstr(out, &*entry.usage)
    });
    let line = format_expand_cstring(ft, template);
    if !line.is_empty() {
        invocation::print(execution_client, |out| write_cstr(out, &*line));
    }
}
async fn cmd_list_commands(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &ClientWeak,
) -> ExecOutcome {
    let queue_client = execution_client.upgrade();
    let args = cmd_get_args(self_0);
    let template: &CStr = args_get(args, 'F' as i32 as u_char).unwrap_or(LIST_COMMANDS_TEMPLATE);
    let cf = invocation::format(self_0, cmd_ctx, execution_client);
    let mut ft_owner = format_create(
        queue_client.as_ref(),
        Some(&cf),
        FORMAT_NONE,
        0 as ::core::ffi::c_int,
    );
    let ft = &mut *ft_owner;
    format_defaults(
        ft,
        None,
        None,
        (tiri_core::refbox::Weak::new()).clone(),
        None,
    );
    if let Some(command) = args_string(args, 0 as u_int) {
        match cmd_find(command) {
            Ok(found) => {
                cmd_list_single_command(found, ft, template, execution_client);
            }
            Err(cause) => {
                invocation::error(self_0, execution_client, |out| write_cstr(out, &*cause));
                drop(ft_owner);
                return ExecOutcome::err();
            }
        }
    } else {
        for &entry in cmd_table() {
            cmd_list_single_command(entry, ft, template, execution_client);
        }
    }
    drop(ft_owner);
    ExecOutcome::ok()
}
