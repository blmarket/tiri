use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::{args_get, args_has, args_parse};
use tiri_core::events::events_fire_window;
use tiri_core::format::bytes::write_cstr;
use tiri_core::format::format_single_cstring;
use tiri_core::names::default_window_name_cstring;
use tiri_core::options::{options_get_number, options_set_number};
use tiri_core::shared::client::ClientWeak;
use tiri_core::shared::window::WindowRef;
use tiri_core::window::Window as _;
use tiri_core::winlink::winlink_window;

use tiri_core::server_client::Client as _;
use tiri_core::server_fn::{
    server_link_window, server_redraw_session, server_status_session_group, server_unlink_window,
    server_unzoom_window,
};
use tiri_core::session::Session;

use crate::shared::command::{
    CMD_FIND_PANE, CMD_FIND_WINDOW, CMD_FIND_WINDOW_INDEX, cmd, cmd_entry, cmd_entry_flag,
};
use tiri_core::shared::abi::u_char;
use tiri_core::shared::client::ClientRef;
use tiri_core::shared::session::SessionRef;
use tiri_core::shared::target::Target as cmd_find_state;

use tiri_core::shared::window::winlink;
use tiri_core::tmux::{check_name, clean_name_cstring};
use tiri_core::window::{winlink_find_by_index, winlink_find_by_window, winlink_shuffle_up};
use tiri_core::window_pane::WindowPane as _;

pub const BREAK_PANE_TEMPLATE: &std::ffi::CStr = c"#{session_name}:#{window_index}.#{pane_index}";
use std::ffi::CStr;

pub static cmd_break_pane_entry: cmd_entry = {
    cmd_entry {
        name: c"break-pane",
        alias: Some(c"breakp"),
        args: args_parse {
            template: c"abdPF:n:s:t:",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-abdP] [-F format] [-n window-name] [-s src-pane] [-t dst-window]",
        source: cmd_entry_flag {
            flag: b's',
            type_0: CMD_FIND_PANE,
            flags: 0 as ::core::ffi::c_int,
        },
        target: cmd_entry_flag {
            flag: b't',
            type_0: CMD_FIND_WINDOW,
            flags: CMD_FIND_WINDOW_INDEX,
        },
        flags: 0 as ::core::ffi::c_int,
        exec: Some(|cmd, ctx, client, source, target, tc, _| {
            Box::pin(cmd_break_pane_exec(cmd, ctx, client, source, target, tc))
        }),
    }
};
async fn cmd_break_pane_exec(
    self_0: &cmd,
    cmd_ctx: &mut Context,
    execution_client: &ClientWeak,
    source_target: &Target,
    command_target: &Target,
    target_client: &ClientWeak,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let target = command_target.clone();
    let source = source_target.clone();
    let tc_owner = target_client.upgrade();
    let mut tc: Option<ClientRef> = tc_owner.clone();
    let mut wl: tiri_core::refbox::Weak<winlink> = source.winlink_handle();
    let mut src_s: Option<SessionRef> = source.session_handle();
    let mut dst_s: Option<SessionRef> = target.session_handle();
    let pane_owner = source.pane_handle().expect("live break pane");
    let source_window = winlink_window(&wl).expect("live source window");
    let result = (|| {
        let mut idx: ::core::ffi::c_int = target.idx;
        let mut before: ::core::ffi::c_int = 0;
        let mut old_idx: ::core::ffi::c_int = wl.try_borrow().expect("live winlink").idx;
        let mut name: Option<&CStr> = args_get(args, 'n' as i32 as u_char);
        if name.is_some_and(|name| !check_name(name)) {
            invocation::error(self_0, execution_client, |out| {
                out.write_all(b"invalid window name: ")?;
                write_cstr(out, name)
            });
            return ExecOutcome::err();
        }
        before = args_has(args, 'b' as i32 as u_char);
        if args_has(args, 'a' as i32 as u_char) != 0 || before != 0 {
            if target.winlink_handle().is_alive() {
                idx = winlink_shuffle_up(
                    dst_s.as_ref().expect("live session"),
                    (target.winlink_handle()).clone(),
                    before,
                );
            } else {
                idx = winlink_shuffle_up(
                    dst_s.as_ref().expect("live session"),
                    (dst_s.as_ref().expect("live session").current_winlink()).clone(),
                    before,
                );
            }
            if idx == -(1 as ::core::ffi::c_int) {
                return ExecOutcome::err();
            }
        }
        server_unzoom_window(&source_window);
        if source_window.pane_snapshot().len() == 1 {
            if let Err(link_error) = server_link_window(
                src_s.as_ref().expect("live session"),
                wl.clone(),
                dst_s.as_ref().expect("live session"),
                idx,
                0 as ::core::ffi::c_int,
                (args_has(args, 'd' as i32 as u_char) == 0) as ::core::ffi::c_int,
            ) {
                invocation::error(self_0, execution_client, |out| {
                    write_cstr(out, &*link_error)
                });
                return ExecOutcome::err();
            }
            if let Some(name) = name {
                source_window.rename(name, false);
                options_set_number(
                    &mut source_window.borrow_options_mut(),
                    c"automatic-rename",
                    0,
                );
            }
            server_unlink_window(src_s.as_ref().expect("live session"), wl.clone());
            wl = dst_s
                .as_ref()
                .expect("live session")
                .with_winlinks(|links| winlink_find_by_window(links, &source_window));
            if !wl.is_alive() {
                return ExecOutcome::err();
            }
            let new_idx = wl.try_borrow().expect("live winlink").idx;
            pane_owner.notify_moved(&source_window, old_idx, &source_window, new_idx);
        } else {
            if idx != -(1 as ::core::ffi::c_int)
                && dst_s
                    .as_ref()
                    .expect("live session")
                    .with_winlinks(|links| winlink_find_by_index(links, idx))
                    .is_alive()
            {
                invocation::error(self_0, execution_client, |out| {
                    write!(out, "index in use: {}", (idx) as i32)
                });
                return ExecOutcome::err();
            }
            ClientRef::forget_pane(&pane_owner);
            let rest = source_window
                .pane_snapshot()
                .iter()
                .filter_map(std::rc::Weak::upgrade)
                .filter(|pane| !std::rc::Rc::ptr_eq(pane, &pane_owner))
                .collect::<Vec<_>>();
            source_window
                .rearrange_panes(&rest)
                .expect("a removal is never refused");
            let (sx, sy) = source_window.size();
            let (xpixel, ypixel) = source_window.cell_size();
            let window = tiri_core::window::window_create(sx, sy, xpixel, ypixel);
            let destination = WindowRef::downgrade(&window);
            pane_owner.reparent(&window);
            window.set_latest_client(tc.as_ref());
            window
                .rearrange_panes(std::slice::from_ref(&pane_owner))
                .expect("a first pane always fits");
            if let Some(name) = name {
                let cleaned = clean_name_cstring(name, 0)
                    .expect("check_name validated the explicit window name");
                window.initialize_name(cleaned, true);
            } else {
                window.initialize_name(default_window_name_cstring(&window), false);
            }
            window.refresh_fill_cells();
            if idx == -(1 as ::core::ffi::c_int) {
                idx = (-(1 as ::core::ffi::c_int) as ::core::ffi::c_longlong
                    - options_get_number(
                        &dst_s.as_ref().expect("live session").borrow_options_mut(),
                        c"base-index",
                    )) as ::core::ffi::c_int;
            }
            let destination_session = target
                .session_handle()
                .expect("break-pane destination session");
            wl = match tiri_core::session::Session::attach_window(
                &destination_session,
                &window,
                idx,
            ) {
                Ok(wl) => wl,
                Err(error) => {
                    invocation::error(self_0, execution_client, |out| write_cstr(out, &*error));
                    drop(window);
                    return ExecOutcome::err();
                }
            };
            pane_owner.mark_changed();
            pane_owner.refresh_palette();
            drop(window);
            events_fire_window(
                c"window-created",
                destination.upgrade().expect("live destination window"),
            );
            let new_idx = wl.try_borrow().expect("live winlink").idx;
            pane_owner.notify_moved(
                &source_window,
                old_idx,
                &destination.upgrade().expect("live destination window"),
                new_idx,
            );
            if args_has(args, 'd' as i32 as u_char) == 0 {
                (dst_s.as_ref().expect("live session")).select_index(new_idx);
                cmd_ctx.current = cmd_find_state::from_session(
                    dst_s.as_ref().expect("live session"),
                    0 as ::core::ffi::c_int,
                );
            }
            server_redraw_session(src_s.as_ref().expect("live session"));
            if !tiri_core::shared::rc::same(src_s.as_ref(), dst_s.as_ref()) {
                server_redraw_session(dst_s.as_ref().expect("live session"));
            }
            server_status_session_group(src_s.as_ref().expect("live session"));
            if !tiri_core::shared::rc::same(src_s.as_ref(), dst_s.as_ref()) {
                server_status_session_group(dst_s.as_ref().expect("live session"));
            }
        }
        if args_has(args, 'P' as i32 as u_char) != 0 {
            let template = args_get(args, 'F' as i32 as u_char).unwrap_or(BREAK_PANE_TEMPLATE);
            let cf = invocation::format(self_0, cmd_ctx, execution_client);
            let cp = format_single_cstring(
                Some(&cf),
                template,
                tc.as_ref(),
                dst_s.as_ref(),
                wl.clone(),
                Some(&pane_owner),
            );
            invocation::print(execution_client, |out| write_cstr(out, &*cp));
        }
        ExecOutcome::ok()
    })();
    drop(source_window);
    result
}
