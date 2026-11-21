use crate::cmd::find::TargetLookup as _;
use crate::cmd::invocation::{self, ExecOutcome};
use crate::cmd::{cmd_get_args, cmd_get_entry};
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::{args_get, args_has, args_parse};
use tiri_core::format::bytes::write_cstr;
use tiri_core::options::options_get_number;
use tiri_core::resize::recalculate_sizes;
use tiri_core::server_fn::{server_link_window, server_status_session, server_unlink_window};
use tiri_core::shared::client::ClientWeak;

use crate::shared::command::{
    CMD_FIND_PANE, CMD_FIND_QUIET, CMD_FIND_SESSION, CMD_FIND_WINDOW, CMD_FIND_WINDOW_INDEX, cmd,
    cmd_entry, cmd_entry_flag,
};
use tiri_core::session::Session;
use tiri_core::shared::abi::u_char;
use tiri_core::shared::session::SessionRef;
use tiri_core::shared::target::Target as cmd_find_state;
use tiri_core::shared::window::winlink;
use tiri_core::window::winlink_shuffle_up;
pub static cmd_move_window_entry: cmd_entry = {
    cmd_entry {
        name: c"move-window",
        alias: Some(c"movew"),
        args: args_parse {
            template: c"abdkrs:t:",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-abdkr] [-s src-window] [-t dst-window]",
        source: cmd_entry_flag {
            flag: b's',
            type_0: CMD_FIND_WINDOW,
            flags: 0 as ::core::ffi::c_int,
        },
        target: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        flags: 0 as ::core::ffi::c_int,
        exec: Some(|cmd, ctx, client, source, _, _, _| {
            Box::pin(cmd_move_window_exec(cmd, ctx, client, source))
        }),
    }
};
pub static cmd_link_window_entry: cmd_entry = {
    cmd_entry {
        name: c"link-window",
        alias: Some(c"linkw"),
        args: args_parse {
            template: c"abdks:t:",
            lower: 0 as ::core::ffi::c_int,
            upper: 0 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-abdk] [-s src-window] [-t dst-window]",
        source: cmd_entry_flag {
            flag: b's',
            type_0: CMD_FIND_WINDOW,
            flags: 0 as ::core::ffi::c_int,
        },
        target: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        flags: 0 as ::core::ffi::c_int,
        exec: Some(|cmd, ctx, client, source, _, _, _| {
            Box::pin(cmd_move_window_exec(cmd, ctx, client, source))
        }),
    }
};
async fn cmd_move_window_exec(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &ClientWeak,
    source_target: &Target,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let source = source_target.clone();
    let mut target: cmd_find_state = cmd_find_state {
        flags: 0,
        s: Default::default(),
        wl: Default::default(),
        w: Default::default(),
        wp: Default::default(),
        idx: 0,
    };
    let tflag = args_get(args, 't' as i32 as u_char);
    let mut src: Option<SessionRef> = source.session_handle();
    let mut dst: Option<SessionRef> = None;
    let mut wl: tiri_core::refbox::Weak<winlink> = source.winlink_handle();
    let mut idx: ::core::ffi::c_int = 0;
    let mut kflag: ::core::ffi::c_int = 0;
    let mut dflag: ::core::ffi::c_int = 0;
    let mut sflag: ::core::ffi::c_int = 0;
    let mut before: ::core::ffi::c_int = 0;
    if args_has(args, 'r' as i32 as u_char) != 0 {
        if target.find_target(self_0, cmd_ctx, execution_client, tflag, CMD_FIND_SESSION, CMD_FIND_QUIET)
            != 0 as ::core::ffi::c_int
        {
            return ExecOutcome::err();
        }
        target
            .session_handle()
            .expect("live session")
            .renumber_windows();
        recalculate_sizes();
        server_status_session(&target.session_handle().expect("live session"));
        return ExecOutcome::ok();
    }
    if target.find_target(
        self_0,
        cmd_ctx,
        execution_client,
        tflag,
        CMD_FIND_WINDOW,
        CMD_FIND_WINDOW_INDEX,
    ) != 0 as ::core::ffi::c_int
    {
        return ExecOutcome::err();
    }
    dst = target.session_handle();
    idx = target.idx;
    kflag = args_has(args, 'k' as i32 as u_char);
    dflag = args_has(args, 'd' as i32 as u_char);
    sflag = args_has(args, 's' as i32 as u_char);
    before = args_has(args, 'b' as i32 as u_char);
    if args_has(args, 'a' as i32 as u_char) != 0 || before != 0 {
        if target.winlink_handle().is_alive() {
            idx = winlink_shuffle_up(
                dst.as_ref().expect("live session"),
                (target.winlink_handle()).clone(),
                before,
            );
        } else {
            idx = winlink_shuffle_up(
                dst.as_ref().expect("live session"),
                (dst.as_ref().expect("live session").current_winlink()).clone(),
                before,
            );
        }
        if idx == -(1 as ::core::ffi::c_int) {
            return ExecOutcome::err();
        }
    }
    if let Err(cause) = server_link_window(
        src.as_ref().expect("live session"),
        wl.clone(),
        dst.as_ref().expect("live session"),
        idx,
        kflag,
        (dflag == 0) as ::core::ffi::c_int,
    ) {
        invocation::error(self_0, execution_client, |out| write_cstr(out, &*cause));
        return ExecOutcome::err();
    }
    if std::ptr::eq(cmd_get_entry(self_0), &cmd_move_window_entry) {
        server_unlink_window(src.as_ref().expect("live session"), wl.clone());
    }
    if sflag == 0
        && options_get_number(
            &src.as_ref().expect("live session").borrow_options_mut(),
            c"renumber-windows",
        ) != 0
    {
        (src.as_ref().expect("live session")).renumber_windows();
    }
    recalculate_sizes();
    ExecOutcome::ok()
}
