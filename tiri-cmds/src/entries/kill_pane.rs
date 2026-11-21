use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use std::ffi::CStr;
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::{args_get, args_has, args_parse};
use tiri_core::format::{format_create, format_defaults, format_expand_cstring, format_true};
use tiri_core::server_client::Client as _;
use tiri_core::shared::client::{ClientRef, ClientWeak};
use tiri_core::winlink::winlink_window;

use crate::shared::command::{CMD_AFTERHOOK, CMD_FIND_PANE, cmd, cmd_entry, cmd_entry_flag};
use tiri_core::server_fn::{server_kill_pane, server_redraw_window, server_unzoom_window};
use tiri_core::shared::abi::u_char;
use tiri_core::shared::format::FORMAT_NONE;
use tiri_core::shared::pane::window_pane;
use tiri_core::shared::session::SessionRef;
use tiri_core::shared::window::winlink;
use tiri_core::window::Window;
pub static cmd_kill_pane_entry: cmd_entry = {
    cmd_entry {
        name: c"kill-pane",
        alias: Some(c"killp"),
        args: args_parse {
            template: c"af:t:",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-a] [-f filter] [-t target-pane]",
        source: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        target: cmd_entry_flag {
            flag: b't',
            type_0: CMD_FIND_PANE,
            flags: 0 as ::core::ffi::c_int,
        },
        flags: CMD_AFTERHOOK,
        exec: Some(|cmd, ctx, client, _, target, _, _| {
            Box::pin(cmd_kill_pane_exec(cmd, ctx, client, target))
        }),
    }
};
async fn cmd_kill_pane_exec(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &ClientWeak,
    command_target: &Target,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let target = command_target.clone();
    let pane_owner = target.wp.upgrade();
    let mut filter: Option<&CStr> = args_get(args, 'f' as i32 as u_char);
    if filter.is_some() && args_has(args, 'a' as i32 as u_char) == 0 {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"-f only valid with -a")
        });
        return ExecOutcome::err();
    }
    if args_has(args, 'a' as i32 as u_char) != 0 {
        return cmd_kill_pane_all(self_0, cmd_ctx, execution_client, command_target, filter);
    }
    let Some(pane_owner) = pane_owner else {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"no active pane to kill")
        });
        return ExecOutcome::err();
    };
    server_kill_pane(&pane_owner);
    ExecOutcome::ok()
}
fn cmd_kill_pane_all(
    command_ref: &cmd,
    cmd_ctx: &Context,
    execution_client: &ClientWeak,
    command_target: &Target,
    filter: Option<&CStr>,
) -> ExecOutcome {
    let target = command_target.clone();
    let mut s: Option<SessionRef> = target.session_handle();
    let mut wl: tiri_core::refbox::Weak<winlink> = target.winlink_handle();
    let target_pane = target.pane_handle().expect("kill target pane");
    server_unzoom_window((winlink_window(&wl).as_ref()).expect("live window"));
    let panes = winlink_window(&wl)
        .map(|window| window.pane_snapshot())
        .unwrap_or_default();
    for pane_owner in panes.iter().filter_map(std::rc::Weak::upgrade) {
        if !std::rc::Rc::ptr_eq(&pane_owner, &target_pane)
            && cmd_kill_pane_filter(
                command_ref,
                cmd_ctx,
                execution_client,
                s.as_ref().expect("live session"),
                wl.clone(),
                &pane_owner,
                filter,
            ) != 0
        {
            ClientRef::forget_pane(&pane_owner);
            winlink_window(&wl)
                .expect("live window")
                .remove_pane(&pane_owner);
        }
    }
    server_redraw_window((winlink_window(&wl).as_ref()).expect("live window"));
    ExecOutcome::ok()
}
fn cmd_kill_pane_filter(
    command_ref: &cmd,
    cmd_ctx: &Context,
    execution_client: &ClientWeak,
    s_owner: &SessionRef,
    mut wl: tiri_core::refbox::Weak<winlink>,
    pane_owner: &std::rc::Rc<std::cell::RefCell<window_pane>>,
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
    format_defaults(ft, None, Some(s_owner), wl.clone(), Some(pane_owner));
    let expanded = format_expand_cstring(ft, filter);
    let flag = format_true(&expanded);
    drop(ft_owner);
    ::core::ffi::c_int::from(flag)
}
