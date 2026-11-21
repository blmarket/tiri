use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use tiri_core::actions::Target;
use tiri_core::arguments::{args_has, args_parse};
use tiri_core::events::events_fire_window;
use tiri_core::server_client::Client as _;
use tiri_core::shared::client::{ClientRef, ClientWeak};
use tiri_core::window::Window as _;

use crate::shared::command::{
    CMD_FIND_DEFAULT_MARKED, CMD_FIND_PANE, cmd, cmd_entry, cmd_entry_flag,
};
use std::rc::Rc;
use tiri_core::server_fn::server_redraw_window;
use tiri_core::shared::abi::u_char;
use tiri_core::shared::window::WindowRef;
use tiri_core::window_pane::WindowPane as _;
pub static cmd_swap_pane_entry: cmd_entry = {
    cmd_entry {
        name: c"swap-pane",
        alias: Some(c"swapp"),
        args: args_parse {
            template: c"dDs:t:UZ",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-dDUZ] [-s src-pane] [-t dst-pane]",
        source: cmd_entry_flag {
            flag: b's',
            type_0: CMD_FIND_PANE,
            flags: CMD_FIND_DEFAULT_MARKED,
        },
        target: cmd_entry_flag {
            flag: b't',
            type_0: CMD_FIND_PANE,
            flags: 0 as ::core::ffi::c_int,
        },
        flags: 0 as ::core::ffi::c_int,
        exec: Some(|cmd, _, client, source, target, _, _| {
            Box::pin(cmd_swap_pane_exec(cmd, client, source, target))
        }),
    }
};
async fn cmd_swap_pane_exec(
    self_0: &cmd,
    execution_client: &ClientWeak,
    source_target: &Target,
    command_target: &Target,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let source = source_target.clone();
    let target = command_target.clone();
    let mut src_idx: ::core::ffi::c_int = 0;
    let mut dst_idx: ::core::ffi::c_int = 0;
    let dst_window_owner = target.w.upgrade().expect("live swap target window");
    let dst_pane_owner = target.wp.upgrade().expect("live swap target pane");

    dst_idx = (target.winlink_handle())
        .try_borrow()
        .expect("live winlink")
        .idx;
    let mut src_window_owner = source.w.upgrade().expect("live swap source window");
    let zoom = args_has(args, b'Z') != 0;
    let result = (|| {
        let mut src_pane_owner = source.wp.upgrade().expect("live swap source pane");
        if dst_window_owner.push_zoom(false, zoom) {
            server_redraw_window(&dst_window_owner);
        }

        src_idx = (source.winlink_handle())
            .try_borrow()
            .expect("live winlink")
            .idx;
        if args_has(args, 'D' as i32 as u_char) != 0 {
            let previous = std::mem::replace(&mut src_window_owner, dst_window_owner.clone());
            drop(previous);

            src_pane_owner = dst_window_owner
                .step_pane(Some(&Rc::downgrade(&dst_pane_owner)), false)
                .upgrade()
                .unwrap_or_else(|| dst_pane_owner.clone());
        } else if args_has(args, 'U' as i32 as u_char) != 0 {
            let previous = std::mem::replace(&mut src_window_owner, dst_window_owner.clone());
            drop(previous);

            src_pane_owner = dst_window_owner
                .step_pane(Some(&Rc::downgrade(&dst_pane_owner)), true)
                .upgrade()
                .unwrap_or_else(|| dst_pane_owner.clone());
        }
        if !WindowRef::ptr_eq(&src_window_owner, &dst_window_owner)
            && src_window_owner.push_zoom(false, zoom)
        {
            server_redraw_window(&src_window_owner);
        }
        if !Rc::ptr_eq(&src_pane_owner, &dst_pane_owner) {
            ClientRef::forget_pane(&src_pane_owner);
            ClientRef::forget_pane(&dst_pane_owner);
            src_pane_owner.reparent(&dst_window_owner);
            dst_pane_owner.reparent(&src_window_owner);
            let swapped = |window: &WindowRef| {
                window
                    .pane_snapshot()
                    .iter()
                    .filter_map(std::rc::Weak::upgrade)
                    .map(|pane| {
                        if Rc::ptr_eq(&pane, &src_pane_owner) {
                            dst_pane_owner.clone()
                        } else if Rc::ptr_eq(&pane, &dst_pane_owner) {
                            src_pane_owner.clone()
                        } else {
                            pane
                        }
                    })
                    .collect::<Vec<_>>()
            };
            if WindowRef::ptr_eq(&src_window_owner, &dst_window_owner) {
                dst_window_owner
                    .rearrange_panes(&swapped(&dst_window_owner))
                    .expect("a reorder is never refused");
            } else {
                let dst_before = dst_window_owner
                    .pane_snapshot()
                    .iter()
                    .filter_map(std::rc::Weak::upgrade)
                    .collect::<Vec<_>>();
                let src_order = swapped(&src_window_owner);
                let refused = dst_window_owner
                    .rearrange_panes(&swapped(&dst_window_owner))
                    .err()
                    .or_else(|| {
                        let refused = src_window_owner.rearrange_panes(&src_order).err();
                        if refused.is_some() {
                            dst_pane_owner.reparent(&dst_window_owner);
                            dst_window_owner
                                .rearrange_panes(&dst_before)
                                .expect("the window took this list before");
                        }
                        refused
                    });
                if let Some(reason) = refused {
                    src_pane_owner.reparent(&src_window_owner);
                    dst_pane_owner.reparent(&dst_window_owner);
                    invocation::error(self_0, execution_client, |out| {
                        out.write_all(reason.to_bytes())
                    });
                    return ExecOutcome::err();
                }
            }
            if args_has(args, 'd' as i32 as u_char) == 0 {
                if !WindowRef::ptr_eq(&src_window_owner, &dst_window_owner) {
                    src_window_owner.select_pane(&dst_pane_owner, true);
                    WindowRef::clone(&(dst_window_owner)).select_pane(&src_pane_owner, true);
                } else {
                    src_window_owner.select_pane(&dst_pane_owner, true);
                }
            } else {
                if src_window_owner
                    .active_pane()
                    .ptr_eq(&Rc::downgrade(&src_pane_owner))
                {
                    src_window_owner.select_pane(&dst_pane_owner, true);
                }
                if dst_window_owner
                    .active_pane()
                    .ptr_eq(&Rc::downgrade(&dst_pane_owner))
                {
                    WindowRef::clone(&(dst_window_owner)).select_pane(&src_pane_owner, true);
                }
            }
            if !WindowRef::ptr_eq(&src_window_owner, &dst_window_owner) {
                src_window_owner
                    .borrow_pane_history_mut()
                    .remove(&Rc::downgrade(&src_pane_owner));
                dst_window_owner
                    .borrow_pane_history_mut()
                    .remove(&Rc::downgrade(&dst_pane_owner));
                src_pane_owner.refresh_palette();
                dst_pane_owner.refresh_palette();
                server_redraw_window(&src_window_owner);
            }
            server_redraw_window(&(dst_window_owner));
            if !WindowRef::ptr_eq(&src_window_owner, &dst_window_owner) {
                src_pane_owner.notify_moved(
                    &src_window_owner,
                    src_idx,
                    &WindowRef::clone(&(dst_window_owner)),
                    dst_idx,
                );
                dst_pane_owner.notify_moved(
                    &WindowRef::clone(&(dst_window_owner)),
                    dst_idx,
                    &src_window_owner,
                    src_idx,
                );
            }
            if WindowRef::ptr_eq(&src_window_owner, &dst_window_owner) {
                events_fire_window(
                    c"window-layout-changed",
                    WindowRef::clone(&src_window_owner),
                );
            }
        }
        ExecOutcome::ok()
    })();
    if src_window_owner.pop_zoom() {
        server_redraw_window(&src_window_owner);
    }
    if !WindowRef::ptr_eq(&src_window_owner, &dst_window_owner) && dst_window_owner.pop_zoom() {
        server_redraw_window(&dst_window_owner);
    }
    drop(src_window_owner);
    drop(dst_window_owner);
    result
}
