use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use crate::shared::command::{CMD_FIND_PANE, cmd, cmd_entry, cmd_entry_flag};
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::{args_flag_values, args_get, args_has, args_parse, args_to_vector};
use tiri_core::environ::{environ_create, environ_put};
use tiri_core::format::bytes::write_cstr;
use tiri_core::server_fn::{server_redraw_window_borders, server_status_window};
use tiri_core::shared::abi::u_char;
use tiri_core::shared::client::ClientWeak;
use tiri_core::shared::pane::window_pane;
use tiri_core::shared::session::SessionRef;
use tiri_core::shared::spawn::{SPAWN_EMPTY, SPAWN_KILL, SPAWN_RESPAWN, spawn_context};
use tiri_core::shared::window::winlink;
use tiri_core::window_pane::WindowPane;
pub static cmd_respawn_pane_entry: cmd_entry = {
    cmd_entry {
        name: c"respawn-pane",
        alias: Some(c"respawnp"),
        args: args_parse {
            template: c"c:e:Ekt:",
            lower: 0 as ::core::ffi::c_int,
            upper: -(1 as ::core::ffi::c_int),
            cb: None,
        },
        usage: c"[-Ek] [-c start-directory] [-e environment] [-t target-pane] [shell-command [argument ...]]",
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
        exec: Some(|cmd, ctx, client, _, target, _, _| {
            Box::pin(cmd_respawn_pane_exec(cmd, ctx, client, target))
        }),
    }
};
async fn cmd_respawn_pane_exec(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &ClientWeak,
    command_target: &Target,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let target = command_target.clone();
    let mut sc: spawn_context = spawn_context {
        geometry: None,
        format: None,
        target_session: std::rc::Weak::new(),
        s: std::rc::Weak::new(),
        wl: tiri_core::refbox::Weak::new(),
        tc: std::rc::Weak::new(),
        wp0: std::rc::Weak::new(),
        name: None,
        argv: Vec::new(),
        environ: None,
        idx: 0,
        cwd: None,
        flags: 0,
    };
    let mut argv_owner = Vec::new();
    let mut s: Option<SessionRef> = target.session_handle();
    let mut wl: tiri_core::refbox::Weak<winlink> = target.winlink_handle();
    let wp = target.pane_handle();
    sc.format = Some(invocation::format(self_0, cmd_ctx, execution_client));
    sc.target_session = target.s.clone();
    sc.s = std::rc::Rc::downgrade(s.as_ref().expect("live session"));
    sc.set_wl(wl.clone());
    sc.wp0 = std::rc::Rc::downgrade(wp.as_ref().expect("respawn pane"));
    argv_owner = args_to_vector(args);
    sc.argv = argv_owner;
    sc.environ = Some(environ_create());
    for av in args_flag_values(args, 'e' as i32 as u_char) {
        environ_put(
            sc.environ.as_deref_mut().expect("environment"),
            av.as_string().expect("string argument"),
            0 as ::core::ffi::c_int,
        );
    }
    sc.idx = -(1 as ::core::ffi::c_int);
    sc.cwd = args_get(args, 'c' as i32 as u_char).map(|value| value.to_owned());
    sc.flags = SPAWN_RESPAWN;
    if args_has(args, 'E' as i32 as u_char) != 0 {
        sc.flags |= SPAWN_EMPTY;
    }
    if args_has(args, 'k' as i32 as u_char) != 0 {
        sc.flags |= SPAWN_KILL;
    }
    if let Err(cause) =
        <std::rc::Rc<std::cell::RefCell<window_pane>> as WindowPane>::spawn_process(&mut sc)
    {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"respawn pane failed: ")?;
            write_cstr(out, cause.as_c_str())
        });
        drop(sc.environ.take());
        return ExecOutcome::err();
    }
    wp.as_ref().expect("respawn pane").request_redraw(false);
    let window = wp
        .as_ref()
        .expect("respawn pane")
        .window_observer()
        .upgrade()
        .expect("respawn pane window");
    server_redraw_window_borders(&window);
    server_status_window(&window);
    drop(window);
    ExecOutcome::ok()
}
