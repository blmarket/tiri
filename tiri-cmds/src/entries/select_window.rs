use crate::cmd::invocation::{self, ExecOutcome};
use crate::cmd::{cmd_get_args, cmd_get_entry};
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::{args_has, args_parse};
use tiri_core::resize::recalculate_sizes;
use tiri_core::server_client::Client as _;
use tiri_core::server_fn::server_redraw_session;
use tiri_core::session::Session;
use tiri_core::shared::client::ClientWeak;
use tiri_core::winlink::{winlink_index, winlink_window};

use crate::shared::command::{
    CMD_FIND_PANE, CMD_FIND_SESSION, CMD_FIND_WINDOW, CMD_TARGET_SESSION_USAGE, cmd, cmd_entry,
    cmd_entry_flag,
};
use tiri_core::shared::abi::u_char;
use tiri_core::shared::client::ClientRef;
use tiri_core::shared::session::SessionRef;
use tiri_core::shared::target::Target as cmd_find_state;
use tiri_core::shared::window::winlink;
use tiri_core::window::Window as _;
pub static cmd_select_window_entry: cmd_entry = {
    cmd_entry {
        name: c"select-window",
        alias: Some(c"selectw"),
        args: args_parse {
            template: c"lnpTt:",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-lnpT] [-t target-window]",
        source: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        target: cmd_entry_flag {
            flag: b't',
            type_0: CMD_FIND_WINDOW,
            flags: 0 as ::core::ffi::c_int,
        },
        flags: 0 as ::core::ffi::c_int,
        exec: Some(|cmd, ctx, client, _, target, _, event| {
            Box::pin(cmd_select_window_exec(cmd, ctx, client, target, event))
        }),
    }
};
pub static cmd_next_window_entry: cmd_entry = {
    cmd_entry {
        name: c"next-window",
        alias: Some(c"next"),
        args: args_parse {
            template: c"at:",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-a] [-t target-session]",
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
        exec: Some(|cmd, ctx, client, _, target, _, event| {
            Box::pin(cmd_select_window_exec(cmd, ctx, client, target, event))
        }),
    }
};
pub static cmd_previous_window_entry: cmd_entry = {
    cmd_entry {
        name: c"previous-window",
        alias: Some(c"prev"),
        args: args_parse {
            template: c"at:",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-a] [-t target-session]",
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
        exec: Some(|cmd, ctx, client, _, target, _, event| {
            Box::pin(cmd_select_window_exec(cmd, ctx, client, target, event))
        }),
    }
};
pub static cmd_last_window_entry: cmd_entry = {
    cmd_entry {
        name: c"last-window",
        alias: Some(c"last"),
        args: args_parse {
            template: c"t:",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: CMD_TARGET_SESSION_USAGE,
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
        exec: Some(|cmd, ctx, client, _, target, _, event| {
            Box::pin(cmd_select_window_exec(cmd, ctx, client, target, event))
        }),
    }
};
async fn cmd_select_window_exec(
    self_0: &cmd,
    cmd_ctx: &mut Context,
    execution_client: &mut ClientWeak,
    command_target: &Target,
    on_event: &mut invocation::HandleEvent<'_>,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let c_owner = execution_client.upgrade();
    let mut c: Option<ClientRef> = c_owner.clone();
    let target = command_target.clone();
    let mut wl: tiri_core::refbox::Weak<winlink> = target.winlink_handle();
    let mut s: Option<SessionRef> = target.session_handle();
    let mut next: ::core::ffi::c_int = 0;
    let mut previous: ::core::ffi::c_int = 0;
    let mut last: ::core::ffi::c_int = 0;
    let mut activity: ::core::ffi::c_int = 0;
    next = (std::ptr::eq(cmd_get_entry(self_0), &cmd_next_window_entry)) as ::core::ffi::c_int;
    if args_has(args, 'n' as i32 as u_char) != 0 {
        next = 1 as ::core::ffi::c_int;
    }
    previous =
        (std::ptr::eq(cmd_get_entry(self_0), &cmd_previous_window_entry)) as ::core::ffi::c_int;
    if args_has(args, 'p' as i32 as u_char) != 0 {
        previous = 1 as ::core::ffi::c_int;
    }
    last = (std::ptr::eq(cmd_get_entry(self_0), &cmd_last_window_entry)) as ::core::ffi::c_int;
    if args_has(args, 'l' as i32 as u_char) != 0 {
        last = 1 as ::core::ffi::c_int;
    }
    if next != 0 || previous != 0 || last != 0 {
        activity = args_has(args, 'a' as i32 as u_char);
        if next != 0 {
            if (s.as_ref().expect("live session")).select_adjacent_window(false, (activity) != 0)
                != 0 as ::core::ffi::c_int
            {
                invocation::error(self_0, execution_client, |out| {
                    out.write_all(b"no next window")
                });
                return ExecOutcome::err();
            }
        } else if previous != 0 {
            if (s.as_ref().expect("live session")).select_adjacent_window(true, (activity) != 0)
                != 0 as ::core::ffi::c_int
            {
                invocation::error(self_0, execution_client, |out| {
                    out.write_all(b"no previous window")
                });
                return ExecOutcome::err();
            }
        } else if (s.as_ref().expect("live session")).select_last_window()
            != 0 as ::core::ffi::c_int
        {
            invocation::error(self_0, execution_client, |out| {
                out.write_all(b"no last window")
            });
            return ExecOutcome::err();
        }
        cmd_ctx.current = cmd_find_state::from_session(
            s.as_ref().expect("live session"),
            0 as ::core::ffi::c_int,
        );
        server_redraw_session(s.as_ref().expect("live session"));
        {
            let hook_target = cmd_ctx.current.clone();
            on_event(
                cmd_ctx,
                execution_client,
                invocation::CommandEvent::Hook(&hook_target, c"after-select-window"),
            );
        }
    } else {
        if args_has(args, 'T' as i32 as u_char) != 0
            && wl == s.as_ref().expect("live session").current_winlink()
        {
            if (s.as_ref().expect("live session")).select_last_window() != 0 as ::core::ffi::c_int {
                invocation::error(self_0, execution_client, |out| {
                    out.write_all(b"no last window")
                });
                return ExecOutcome::err();
            }
            if tiri_core::shared::rc::same(
                cmd_ctx.current.session_handle().as_ref(),
                s.as_ref(),
            ) {
                cmd_ctx.current = cmd_find_state::from_session(
                    s.as_ref().expect("live session"),
                    0 as ::core::ffi::c_int,
                );
            }
            server_redraw_session(s.as_ref().expect("live session"));
        } else if (s.as_ref().expect("live session")).select_index(winlink_index(&wl))
            == 0 as ::core::ffi::c_int
        {
            cmd_ctx.current = cmd_find_state::from_session(
                s.as_ref().expect("live session"),
                0 as ::core::ffi::c_int,
            );
            server_redraw_session(s.as_ref().expect("live session"));
        }
        {
            let hook_target = cmd_ctx.current.clone();
            on_event(
                cmd_ctx,
                execution_client,
                invocation::CommandEvent::Hook(&hook_target, c"after-select-window"),
            );
        }
    }
    if !c.is_none()
        && !c
            .as_ref()
            .expect("live client")
            .attached_session()
            .upgrade()
            .is_none()
    {
        winlink_window(&s.as_ref().expect("live session").current_winlink())
            .expect("live window")
            .set_latest_client(c.as_ref());
    }
    recalculate_sizes();
    ExecOutcome::ok()
}
