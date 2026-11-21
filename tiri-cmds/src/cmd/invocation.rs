use crate::cmd::cmd_get_args;
use crate::cmd::find::TargetLookup as _;
use crate::shared::command::{CMDQ_STATE_NOHOOKS, cmd, cmd_entry_flag};
use std::cell::Cell;
use std::ffi::{CStr, CString};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use tiri_core::actions::{CmdFailed, CmdResult, Context, ProgramRef, Target};
use tiri_core::arguments::{
    args_count, args_flag_values, args_flags, args_get, args_print_cstring, args_string,
};
use tiri_core::control::control_write_guard;
use tiri_core::events_payload::{
    event_payload_create, event_payload_set_string, event_payload_set_target,
};
use tiri_core::format::bytes::{format_message_with, write_cstr};
use tiri_core::format::{format_create_from_state, format_single_from_state_cstring};
use tiri_core::hooks::{HookCommandContext, hooks_fire_command};
use tiri_core::server_client::Client as _;
use tiri_core::shared::abi::{time_t, u_char, u_int, uint64_t};
use tiri_core::shared::client::{CLIENT_CONTROL, ClientRef, ClientWeak};
use tiri_core::shared::format::{CommandFormat, format_tree};
use tiri_core::shared::key::{KEYC_NONE, key_event};

pub type Tail = Box<dyn for<'c> FnOnce(&'c mut Context) -> Pin<Box<dyn Future<Output = ()> + 'c>>>;

pub struct ExecOutcome {
    pub result: CmdResult,
    pub tail: Option<Tail>,
}

impl ExecOutcome {
    pub fn ok() -> Self {
        Self {
            result: Ok(()),
            tail: None,
        }
    }

    pub fn err() -> Self {
        Self {
            result: Err(CmdFailed),
            tail: None,
        }
    }

    pub fn tail<F>(f: F) -> Self
    where
        F: for<'c> FnOnce(&'c mut Context) -> Pin<Box<dyn Future<Output = ()> + 'c>> + 'static,
    {
        Self {
            result: Ok(()),
            tail: Some(Box::new(f)),
        }
    }

    pub fn commands(cmdlist: Rc<crate::shared::command::cmd_list>) -> Self {
        if cmdlist.groups.iter().all(Vec::is_empty) {
            drop(cmdlist);
            return Self::ok();
        }
        Self::tail(move |ctx| {
            Box::pin(async move {
                let _ = crate::cmd::run::run_list(&cmdlist, ctx).await;
            })
        })
    }
}

thread_local! {
    static NEXT_INVOCATION_ID: Cell<usize> = const { Cell::new(1) };
}

pub(super) fn next_invocation_id() -> usize {
    NEXT_INVOCATION_ID.with(|cell| {
        let id = cell.get();
        cell.set(id.wrapping_add(1));
        id
    })
}

pub enum CommandEvent<'a> {
    Suspend,
    Hook(&'a Target, &'static CStr),
}

pub type HandleEvent<'a> = dyn FnMut(&Context, &mut ClientWeak, CommandEvent<'_>) + 'a;

pub fn event(ctx: &Context) -> key_event {
    ctx.event.as_ref().map_or_else(
        || key_event {
            client: ClientWeak::new(),
            key: KEYC_NONE,
            m: Default::default(),
            bytes: None,
        },
        key_event::metadata_snapshot,
    )
}

pub fn format(command: &cmd, ctx: &Context, client: &ClientWeak) -> CommandFormat {
    CommandFormat::new(
        client.clone(),
        Some(command.entry.name),
        ctx.event.as_ref().map(|e| e.m).unwrap_or_default(),
        ctx.formats.as_deref(),
    )
}

pub fn format_from_target(
    command: &cmd,
    ctx: &Context,
    client: &ClientWeak,
    tc: &ClientWeak,
    target: &Target,
) -> Box<format_tree> {
    format_create_from_state(
        Some(&format(command, ctx, client)),
        tc.upgrade().as_ref(),
        target,
    )
}

pub fn format_single(
    command: &cmd,
    ctx: &Context,
    client: &ClientWeak,
    tc: &ClientWeak,
    target: &Target,
    fmt: &CStr,
) -> CString {
    format_single_from_state_cstring(
        Some(&format(command, ctx, client)),
        fmt,
        tc.upgrade().as_ref(),
        target,
    )
}

pub fn error(
    command: &cmd,
    client: &ClientWeak,
    write: impl FnOnce(&mut dyn std::io::Write) -> std::io::Result<()>,
) {
    let client = client.upgrade();
    let source = command
        .file
        .as_deref()
        .filter(|_| client.is_none())
        .map(|file| (file, command.line));
    ClientRef::report_error(client.as_ref(), source, write);
}

pub(super) fn collect_hook(
    hooks: &mut Vec<(ProgramRef, Context)>,
    id: usize,
    command: &cmd,
    ctx: &Context,
    client: &ClientWeak,
    current: Option<&Target>,
    name: &CStr,
) {
    if ctx.flags & CMDQ_STATE_NOHOOKS != 0 {
        return;
    }
    let args_0 = cmd_get_args(command);
    let mut ep = event_payload_create();
    if let Some(current) = current {
        event_payload_set_target(&mut ep, current);
    }
    let arguments = args_print_cstring(args_0);
    event_payload_set_string(&mut ep, c"arguments", |out| write_cstr(out, &*arguments));
    let mut i: u_int = 0;
    while i < args_count(args_0) {
        let key = format_message_with(|out| write!(out, "argument_{}", i));
        event_payload_set_string(&mut ep, &key, |out| write_cstr(out, args_string(args_0, i)));
        i = i.wrapping_add(1);
    }
    for flag in args_flags(args_0) {
        let value = args_get(args_0, flag as u_char);
        let key = format_message_with(|out| {
            out.write_all(b"flag_")?;
            out.write_all(&[flag])
        });
        if value.is_none() {
            event_payload_set_string(&mut ep, &key, |out| out.write_all(b"1"));
        } else {
            event_payload_set_string(&mut ep, &key, |out| write_cstr(out, value));
        }
        i = 0;
        for av in args_flag_values(args_0, flag as u_char) {
            let key = format_message_with(|out| {
                out.write_all(b"flag_")?;
                out.write_all(&[flag])?;
                write!(out, "_{}", i)
            });
            event_payload_set_string(&mut ep, &key, |out| write_cstr(out, av.as_string()));
            i = i.wrapping_add(1);
        }
    }
    let tasks = hooks_fire_command(id, &hook_context(command, ctx, client), name, ep);
    hooks.extend(tasks);
}

pub(super) fn find_flag(
    command: &cmd,
    ctx: &Context,
    client: &ClientWeak,
    tc: &ClientWeak,
    flag: &cmd_entry_flag,
) -> Result<Target, CmdFailed> {
    if flag.flag == 0 {
        return Ok(
            Target::from_client(tc.upgrade().as_ref(), 0).unwrap_or_else(|| Target::clear_state(0))
        );
    }
    let mut fs = Target::default();
    if fs.find_target(
        command,
        ctx,
        client,
        args_get(cmd_get_args(command), flag.flag),
        flag.type_0,
        flag.flags,
    ) != 0
    {
        return Err(CmdFailed);
    }
    Ok(fs)
}

pub(super) fn hook_target(ctx: &Context, target: &Target, fallback: &ClientWeak) -> Option<Target> {
    if target.is_valid() {
        Some(target.clone())
    } else if ctx.current.is_valid() {
        Some(ctx.current.clone())
    } else {
        Target::from_client(fallback.upgrade().as_ref(), 0)
    }
}

pub(super) fn hook_context(
    command: &cmd,
    ctx: &Context,
    client: &ClientWeak,
) -> HookCommandContext {
    HookCommandContext {
        flags: ctx.flags,
        event: event(ctx),
        format: format(command, ctx, client),
        source: command.file.clone().map(|file| (file, command.line)),
    }
}

pub(super) fn guard(client: &ClientWeak, guard: &CStr, (time, number): (time_t, u32), flags: i32) {
    if let Some(c) = client
        .upgrade()
        .filter(|c| c.flags() & CLIENT_CONTROL as uint64_t != 0)
    {
        control_write_guard(&c, guard, time as ::core::ffi::c_long, number, flags);
    }
}

pub fn print(
    client: &ClientWeak,
    write: impl FnOnce(&mut dyn std::io::Write) -> std::io::Result<()>,
) {
    ClientRef::print_line(client.upgrade().as_ref(), write);
}

pub fn print_data(client: &ClientWeak, buffer: &mut tiri_core::tiri_buffer::SegmentedBuf) {
    ClientRef::print_to(client.upgrade().as_ref(), true, buffer);
}
