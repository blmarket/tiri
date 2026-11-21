use crate::cmd::invocation::{self, ExecOutcome};
use crate::cmd::{cmd_get_args, cmd_get_entry};
use crate::shared::command::{
    CMD_AFTERHOOK, CMD_BUFFER_USAGE, CMD_CLIENT_CANFAIL, CMD_CLIENT_TFLAG, CMD_FIND_PANE, cmd,
    cmd_entry, cmd_entry_flag,
};
use std::ffi::CStr;
use tiri_core::arguments::{args_count, args_get, args_has, args_parse, args_string};
use tiri_core::paste::{
    paste_buffer_data, paste_free, paste_get_name, paste_get_top, paste_rename, paste_set_owned,
};
use tiri_core::shared::client::{ClientRef, ClientWeak};
use tiri_core::tty::tty_set_selection;
pub static cmd_set_buffer_entry: cmd_entry = {
    cmd_entry {
        name: c"set-buffer",
        alias: Some(c"setb"),
        args: args_parse {
            template: c"ab:t:n:w",
            lower: 0 as ::core::ffi::c_int,
            upper: 1 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-aw] [-b buffer-name] [-n new-buffer-name] [-t target-client] [data]",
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
        flags: CMD_AFTERHOOK | CMD_CLIENT_TFLAG | CMD_CLIENT_CANFAIL,
        exec: Some(|cmd, _, client, _, _, tc, _| Box::pin(cmd_set_buffer_exec(cmd, client, tc))),
    }
};
pub static cmd_delete_buffer_entry: cmd_entry = {
    cmd_entry {
        name: c"delete-buffer",
        alias: Some(c"deleteb"),
        args: args_parse {
            template: c"b:",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: CMD_BUFFER_USAGE,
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
        exec: Some(|cmd, _, client, _, _, tc, _| Box::pin(cmd_set_buffer_exec(cmd, client, tc))),
    }
};
async fn cmd_set_buffer_exec(
    self_0: &cmd,
    execution_client: &ClientWeak,
    target_client: &ClientWeak,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let tc_owner = target_client.upgrade();
    let mut tc: Option<ClientRef> = tc_owner.clone();
    let mut bufname = args_get(args, b'b').map(CStr::to_owned);
    let mut pb = bufname.as_deref().and_then(paste_get_name);
    let mut cause = None;
    let deleting = std::ptr::eq(cmd_get_entry(self_0), &cmd_delete_buffer_entry);
    if deleting || args_has(args, b'n') != 0 {
        if pb.is_none() {
            if let Some(name) = bufname.as_ref() {
                invocation::error(self_0, execution_client, |out| {
                    out.write_all(b"unknown buffer: ")?;
                    out.write_all(name.as_bytes())
                });
                return ExecOutcome::err();
            }
            pb = paste_get_top(Some(&mut bufname));
        }
        let Some(pb) = pb else {
            invocation::error(self_0, execution_client, |out| out.write_all(b"no buffer"));
            return ExecOutcome::err();
        };
        if deleting {
            paste_free(&pb);
            return ExecOutcome::ok();
        }
        if paste_rename(
            bufname.as_deref(),
            Some(args_get(args, b'n').expect("argument is present")),
            Some(&mut cause),
        ) != 0
        {
            invocation::error(self_0, execution_client, |out| {
                out.write_all(cause.as_ref().unwrap().as_bytes())
            });
            return ExecOutcome::err();
        }
        return ExecOutcome::ok();
    }
    if args_count(args) != 1 {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"no data specified")
        });
        return ExecOutcome::err();
    }
    let new_data = args_string(args, 0)
        .expect("argument is present")
        .to_bytes();
    if new_data.is_empty() {
        return ExecOutcome::ok();
    }
    let mut bufdata = Vec::new();
    if args_has(args, b'a') != 0 {
        if let Some(pb) = pb {
            bufdata.extend_from_slice(
                paste_buffer_data(&pb.try_borrow().expect("live paste buffer")).unwrap_or_default(),
            );
        }
    }
    bufdata.extend_from_slice(new_data);
    let selection_data = (args_has(args, b'w') != 0 && !tc.is_none()).then(|| bufdata.clone());
    if paste_set_owned(
        bufdata.into_boxed_slice(),
        bufname.as_deref(),
        Some(&mut cause),
    ) != 0
    {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(cause.as_ref().unwrap().as_bytes())
        });
        return ExecOutcome::err();
    }
    if let Some(selection_data) = selection_data.as_ref() {
        tty_set_selection(tc.as_ref().expect("selection client"), c"", selection_data);
    }
    ExecOutcome::ok()
}
