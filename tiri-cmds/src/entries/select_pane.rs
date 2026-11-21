use crate::cmd::invocation::{self, ExecOutcome};
use crate::cmd::{cmd_get_args, cmd_get_entry};
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::{args_get, args_has, args_parse};
use tiri_core::events::events_fire;
use tiri_core::events_payload::{
    event_payload_create, event_payload_set_int, event_payload_set_pane, event_payload_set_string,
    event_payload_set_target, event_payload_set_window,
};
use tiri_core::format::bytes::write_cstr;
use tiri_core::options::{options_get_string, options_set_string};
use tiri_core::server::{
    marked_pane, server_check_marked, server_clear_marked, server_is_marked, server_set_marked,
};
use tiri_core::server_client::{Client as _, ClientRegistry};
use tiri_core::server_fn::{
    server_redraw_client, server_redraw_window, server_redraw_window_borders, server_status_window,
};
use tiri_core::session::Session;
use tiri_core::shared::client::{ClientRef, ClientWeak};
use tiri_core::shared::layout::Direction;
use tiri_core::shared::window::WindowRef;
use tiri_core::tty::tty_window_bigger;
use tiri_core::window::Window as _;
use tiri_core::winlink::winlink_window;

use tiri_core::window_pane::WindowPane as _;

use crate::shared::command::{CMD_FIND_PANE, CMD_FIND_WINDOW, cmd, cmd_entry, cmd_entry_flag};
use tiri_core::shared::abi::uint64_t;
use tiri_core::shared::client::{CLIENT_CONTROL, CLIENT_REDRAWBORDERS, CLIENT_REDRAWSTATUS};
use tiri_core::shared::target::Target as cmd_find_state;
pub static cmd_select_pane_entry: cmd_entry = {
    cmd_entry {
        name: c"select-pane",
        alias: Some(c"selectp"),
        args: args_parse {
            template: c"DdegLlMmP:RT:t:UZ",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-DdeLlMmRUZ] [-T title] [-t target-pane]",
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
        flags: 0 as ::core::ffi::c_int,
        exec: Some(|cmd, ctx, client, _, target, tc, event| {
            Box::pin(cmd_select_pane_exec(cmd, ctx, client, target, tc, event))
        }),
    }
};
pub static cmd_last_pane_entry: cmd_entry = {
    cmd_entry {
        name: c"last-pane",
        alias: Some(c"lastp"),
        args: args_parse {
            template: c"det:Z",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-deZ] [-t target-window]",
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
        exec: Some(|cmd, ctx, client, _, target, tc, event| {
            Box::pin(cmd_select_pane_exec(cmd, ctx, client, target, tc, event))
        }),
    }
};
fn cmd_select_pane_redraw(w_owner: &WindowRef) {
    let mut c: Option<ClientRef> = None;
    let mut registry_c_owner = ClientRegistry::first();
    c = registry_c_owner.clone();
    while !c.is_none() {
        if !(c
            .as_ref()
            .expect("live client")
            .attached_session()
            .upgrade()
            .is_none()
            || c.as_ref().expect("live client").flags() & CLIENT_CONTROL as uint64_t != 0)
        {
            if winlink_window(
                &c.as_ref()
                    .expect("live client")
                    .attached_session()
                    .upgrade()
                    .expect("live session")
                    .current_winlink(),
            )
            .is_some_and(|owner| WindowRef::ptr_eq(&owner, w_owner))
                && tty_window_bigger(c.as_ref().expect("live client")) != 0
            {
                server_redraw_client(c.as_ref().expect("live client"));
            } else {
                if winlink_window(
                    &c.as_ref()
                        .expect("live client")
                        .attached_session()
                        .upgrade()
                        .expect("live session")
                        .current_winlink(),
                )
                .is_some_and(|owner| WindowRef::ptr_eq(&owner, w_owner))
                {
                    c.as_ref()
                        .expect("live client")
                        .update_flags(CLIENT_REDRAWBORDERS as uint64_t, 0);
                }
                if (c
                    .as_ref()
                    .expect("live client")
                    .attached_session()
                    .upgrade()
                    .expect("live session")
                    .contains_window(w_owner) as i32)
                    != 0
                {
                    c.as_ref()
                        .expect("live client")
                        .update_flags(CLIENT_REDRAWSTATUS as uint64_t, 0);
                }
            }
        }
        registry_c_owner =
            ClientRegistry::next(registry_c_owner.as_ref().expect("current registry client"));
        c = registry_c_owner.clone();
    }
}
fn cmd_select_pane_marked_pane(command: &cmd, command_target: &Target) -> ExecOutcome {
    let arguments = cmd_get_args(command);
    let mut target_state = command_target.clone();
    let target = &mut target_state;
    let pane = target.pane_handle().expect("marked target pane");
    let link = target.winlink_handle();
    let session = target.session_handle();
    let previous = if server_check_marked() != 0 {
        marked_pane.with_borrow(|marked| marked.pane_handle())
    } else {
        None
    };
    if args_has(arguments, b'M') != 0
        || server_is_marked(session.as_ref(), link.clone(), Some(&pane)) != 0
    {
        server_clear_marked();
    } else {
        server_set_marked(session.as_ref(), link, Some(&pane));
    }
    let marked = marked_pane.with_borrow(|marked| marked.pane_handle());
    let mut find = cmd_find_state::default();
    let payload_pane = marked.as_ref().or(previous.as_ref()).unwrap_or(&pane);
    find = cmd_find_state::from_pane(payload_pane, 0)
        .unwrap_or_else(|| cmd_find_state::clear_state(0));
    let mut payload = event_payload_create();
    event_payload_set_target(&mut payload, &find);
    event_payload_set_pane(&mut payload, c"pane", payload_pane.clone());
    if let Some(marked) = marked.as_ref() {
        event_payload_set_pane(&mut payload, c"new_pane", marked.clone());
    }
    event_payload_set_window(
        &mut payload,
        c"window",
        payload_pane
            .window_observer()
            .upgrade()
            .expect("marked pane window"),
    );
    if let Some(previous) = previous.as_ref() {
        event_payload_set_pane(&mut payload, c"old_pane", previous.clone());
    }
    event_payload_set_int(&mut payload, c"marked", marked.is_some() as i32);
    events_fire(c"marked-pane-changed", payload);
    for changed in [previous.as_ref(), marked.as_ref()].into_iter().flatten() {
        changed.invalidate_style();
        let window = changed
            .window_observer()
            .upgrade()
            .expect("marked pane window");
        server_redraw_window_borders(&window);
        server_status_window(&window);
        drop(window);
    }
    ExecOutcome::ok()
}
async fn cmd_select_pane_exec(
    command: &cmd,
    cmd_ctx: &mut Context,
    execution_client: &mut ClientWeak,
    command_target: &Target,
    target_client: &ClientWeak,
    on_event: &mut invocation::HandleEvent<'_>,
) -> ExecOutcome {
    let entry = cmd_get_entry(command);
    let arguments = cmd_get_args(command);
    let mut target_state = command_target.clone();
    let target = &mut target_state;
    let link = target.winlink_handle();
    let original_pane = target.pane_handle().expect("select target pane");
    let window = target.w.upgrade().expect("select target window");
    let zoom = args_has(arguments, b'Z') != 0;
    let result = (|| {
        if args_has(arguments, b'm') != 0 && !original_pane.is_visible() {
            return ExecOutcome::ok();
        }
        if std::ptr::eq(entry, &cmd_last_pane_entry) || args_has(arguments, b'l') != 0 {
            let mut last = window.last_active_pane().upgrade();
            if last.is_none() && window.pane_snapshot().len() == 2 {
                let active = window.active_pane();
                last = window
                    .step_pane(Some(&active), true)
                    .upgrade()
                    .or_else(|| window.step_pane(Some(&active), false).upgrade());
            }
            let Some(last) = last else {
                invocation::error(command, execution_client, |out| {
                    out.write_all(b"no last pane")
                });
                return ExecOutcome::err();
            };
            if args_has(arguments, b'e') != 0 || args_has(arguments, b'd') != 0 {
                last.set_input_enabled(args_has(arguments, b'e') != 0);
                server_redraw_window_borders(&window);
                server_status_window(&window);
            } else {
                let visible = last.is_visible();
                if !visible && window.push_zoom(false, zoom) {
                    server_redraw_window(&window);
                }
                window.redraw_active_switch(Some(&last));
                if window.select_pane(&last, true) != 0 {
                    cmd_ctx.current = cmd_find_state::from_winlink(link.clone(), 0);
                    cmd_select_pane_redraw(&window);
                }
                if !visible && window.pop_zoom() {
                    server_redraw_window(&window);
                }
            }
            return ExecOutcome::ok();
        }
        if args_has(arguments, b'm') != 0 || args_has(arguments, b'M') != 0 {
            return cmd_select_pane_marked_pane(command, command_target);
        }
        if let Some(style) = args_get(arguments, b'P') {
            {
                let mut options = original_pane.borrow_options_mut();
                options_set_string(&mut options, c"window-style", 0, |out| {
                    write_cstr(out, &*style)
                });
                options_set_string(&mut options, c"window-active-style", 0, |out| {
                    write_cstr(out, &*style)
                });
            }
            original_pane.invalidate_style();
        }
        if args_has(arguments, b'g') != 0 {
            let style = options_get_string(&original_pane.borrow_options_mut(), c"window-style");
            invocation::print(execution_client, |out| write_cstr(out, &*style));
            return ExecOutcome::ok();
        }
        let direction = [
            (b'L', Direction::Left),
            (b'R', Direction::Right),
            (b'U', Direction::Up),
            (b'D', Direction::Down),
        ]
        .into_iter()
        .find(|&(flag, _)| args_has(arguments, flag) != 0)
        .map(|(_, direction)| direction);
        let pane = if let Some(direction) = direction {
            window.push_zoom(false, true);
            let selected = window
                .pane_in_direction(&original_pane, direction)
                .upgrade();
            window.pop_zoom();
            let Some(selected) = selected else {
                return ExecOutcome::ok();
            };
            selected
        } else {
            original_pane.clone()
        };
        if args_has(arguments, b'e') != 0 || args_has(arguments, b'd') != 0 {
            pane.set_input_enabled(args_has(arguments, b'e') != 0);
            server_redraw_window_borders(&window);
            server_status_window(&window);
            return ExecOutcome::ok();
        }
        if args_has(arguments, b'T') != 0 {
            let title =
                invocation::format_single(command, cmd_ctx, execution_client, target_client, command_target,  args_get(arguments, b'T').expect("pane title"));
            if pane.set_title(&title) {
                let mut find = cmd_find_state::default();
                find = cmd_find_state::from_pane(&pane, 0)
                    .unwrap_or_else(|| cmd_find_state::clear_state(0));
                let mut payload = event_payload_create();
                event_payload_set_target(&mut payload, &find);
                event_payload_set_pane(&mut payload, c"pane", pane.clone());
                event_payload_set_window(&mut payload, c"window", window.clone());
                event_payload_set_string(&mut payload, c"new_title", |out| {
                    write_cstr(out, &*title)
                });
                events_fire(c"pane-title-changed", payload);
                server_redraw_window_borders(&window);
                server_status_window(&window);
            }
            return ExecOutcome::ok();
        }
        if window.active_pane().ptr_eq(&std::rc::Rc::downgrade(&pane)) {
            return ExecOutcome::ok();
        }
        let visible = pane.is_visible();
        if !visible && window.push_zoom(false, zoom) {
            server_redraw_window(&window);
        }
        window.redraw_active_switch(Some(&pane));
        if window.select_pane(&pane, true) != 0 {
            cmd_ctx.current =
                cmd_find_state::from_winlink_pane(link.clone(), &pane, 0);
        }
        {
            let hook_target = cmd_ctx.current.clone();
            on_event(
                cmd_ctx,
                execution_client,
                invocation::CommandEvent::Hook(&hook_target, c"after-select-pane"),
            );
        }
        cmd_select_pane_redraw(&window);
        if !visible && window.pop_zoom() {
            server_redraw_window(&window);
        }
        ExecOutcome::ok()
    })();
    drop(window);
    result
}
