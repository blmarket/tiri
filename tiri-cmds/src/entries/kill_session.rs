use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use std::ffi::CStr;
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::{args_get, args_has, args_parse};
use tiri_core::format::{format_create, format_defaults, format_expand_cstring, format_true};
use tiri_core::server_fn::{server_destroy_session, server_redraw_session};
use tiri_core::session::{Session, sessions};
use tiri_core::shared::client::ClientWeak;
use tiri_core::winlink::winlink_window;

use crate::shared::command::{CMD_FIND_PANE, CMD_FIND_SESSION, cmd, cmd_entry, cmd_entry_flag};
use tiri_core::shared::abi::u_char;
use tiri_core::shared::format::FORMAT_NONE;
use tiri_core::shared::session::SessionRef;
use tiri_core::shared::tree::RB_NEGINF;
use tiri_core::shared::window::{WINLINK_ALERTFLAGS, winlink};
use tiri_core::window::{Window as _, winlink_next, winlinks_minmax};
pub static cmd_kill_session_entry: cmd_entry = {
    cmd_entry {
        name: c"kill-session",
        alias: None,
        args: args_parse {
            template: c"aCgf:t:",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-aCg] [-f filter] [-t target-session]",
        source: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        target: cmd_entry_flag {
            flag: b't',
            type_0: CMD_FIND_SESSION,
            flags: 0 as ::core::ffi::c_int,
        },
        flags: 0 as ::core::ffi::c_int,
        exec: Some(|cmd, ctx, client, _, target, _, _| {
            Box::pin(cmd_kill_session_exec(cmd, ctx, client, target))
        }),
    }
};
async fn cmd_kill_session_exec(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &ClientWeak,
    command_target: &Target,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let target = command_target.clone();
    let source = target.s.upgrade().expect("live target session");
    let mut sg = tiri_core::refbox::Weak::new();
    let mut wl: tiri_core::refbox::Weak<winlink> = tiri_core::refbox::Weak::new();
    let mut filter: Option<&CStr> = args_get(args, 'f' as i32 as u_char);
    if filter.is_some()
        && (args_has(args, 'a' as i32 as u_char) == 0 || args_has(args, 'C' as i32 as u_char) != 0)
    {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"-f only valid with -a")
        });
        return ExecOutcome::err();
    }
    if args_has(args, 'C' as i32 as u_char) != 0 {
        wl = source.with_winlinks(|links| winlinks_minmax(links, RB_NEGINF));
        while wl.is_alive() {
            winlink_window(&wl)
                .expect("live window")
                .clear_alert_flags();
            wl.try_borrow_mut().expect("live winlink").flags &= !WINLINK_ALERTFLAGS;
            wl = winlink_next(&wl);
        }
        server_redraw_session(&source);
    } else if args_has(args, 'a' as i32 as u_char) != 0 {
        return cmd_kill_session_all(self_0, cmd_ctx, execution_client, command_target, filter);
    } else if args_has(args, 'g' as i32 as u_char) != 0 && {
        sg = tiri_core::session::session_groups::for_session(&std::rc::Rc::downgrade(&source));
        sg.is_alive()
    } {
        for session_owner in tiri_core::session::session_group_members(&sg) {
            server_destroy_session(&session_owner);
            session_owner.destroy((1 as ::core::ffi::c_int) != 0, c"cmd_kill_session_exec");
        }
    } else {
        server_destroy_session(&source);
        source.destroy((1 as ::core::ffi::c_int) != 0, c"cmd_kill_session_exec");
    }
    ExecOutcome::ok()
}
fn cmd_kill_session_all(
    command_ref: &cmd,
    cmd_ctx: &Context,
    execution_client: &ClientWeak,
    command_target: &Target,
    filter: Option<&CStr>,
) -> ExecOutcome {
    let mut s: Option<SessionRef> = command_target.clone().session_handle();
    let mut sloop: Option<SessionRef> = None;
    let mut sloop_owner = sessions::first();
    sloop = sloop_owner.clone();
    while !sloop.is_none() {
        let name = sloop.as_ref().expect("live session").name();
        if !(tiri_core::shared::rc::same(sloop.as_ref(), s.as_ref()))
            && !(cmd_kill_session_filter(
                command_ref,
                cmd_ctx,
                execution_client,
                sloop.as_ref().expect("live session"),
                filter,
            ) == 0)
        {
            server_destroy_session(sloop_owner.as_ref().expect("registered session"));
            (sloop_owner.as_ref().expect("registered session"))
                .destroy((1 as ::core::ffi::c_int) != 0, c"cmd_kill_session_all");
        }
        sloop_owner = sessions::after(&name);
        sloop = sloop_owner.clone();
    }
    ExecOutcome::ok()
}
fn cmd_kill_session_filter(
    command_ref: &cmd,
    cmd_ctx: &Context,
    execution_client: &ClientWeak,
    s_owner: &SessionRef,
    filter: Option<&CStr>,
) -> ::core::ffi::c_int {

    let queue_client = execution_client.upgrade();
    let Some(filter) = filter else {
        return 1 as ::core::ffi::c_int;
    };
    let cf = invocation::format(command_ref, cmd_ctx, execution_client);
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
        Some(s_owner),
        (tiri_core::refbox::Weak::new()).clone(),
        None,
    );
    let expanded = format_expand_cstring(ft, filter);
    let flag = format_true(&expanded);
    drop(ft_owner);
    ::core::ffi::c_int::from(flag)
}
