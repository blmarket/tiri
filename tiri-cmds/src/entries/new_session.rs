use crate::cmd::invocation::{self, ExecOutcome};
use crate::cmd::{cmd_get_args, cmd_get_entry};
use crate::entries::attach_session::cmd_attach_session;
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::{
    args_count, args_flag_values, args_get, args_has, args_parse, args_to_vector,
};
use tiri_core::cfg::{cfg_finished, cfg_show_causes};
use tiri_core::compat::strtonum::strtonum;
use tiri_core::environ::{environ_create, environ_put, environ_update};
use tiri_core::events::events_fire_session;
use tiri_core::format::bytes::write_cstr;
use tiri_core::format::format_single_cstring;
use tiri_core::options::{
    OptionsScope, options_get_number, options_get_string, options_set_string,
};
use tiri_core::server_client::Client as _;
use tiri_core::shared::client::ClientWeak;
use tiri_core::text::numbers::scan_u32_pair;

use crate::shared::command::{
    CMD_FIND_CANFAIL, CMD_FIND_PANE, CMD_FIND_SESSION, CMD_STARTSERVER, CMD_TARGET_SESSION_USAGE,
    CMDQ_STATE_REPEAT, cmd, cmd_entry, cmd_entry_flag,
};
use std::ffi::{CStr, CString};
use tiri_core::options::options;
use tiri_core::session::{
    Session, session_group_add, session_group_synchronize_to, session_groups,
};
use tiri_core::shared::abi::{u_char, u_int, uint64_t};
use tiri_core::shared::client::{CLIENT_ATTACHED, CLIENT_CONTROL, ClientRef};
use tiri_core::shared::environment::environ;
use tiri_core::shared::limits::USHRT_MAX;
use tiri_core::shared::session::SessionRef;
use tiri_core::shared::spawn::spawn_context;
use tiri_core::shared::target::Target as cmd_find_state;
use tiri_core::shared::terminal::termios;
use tiri_core::shared::tree::RB_NEGINF;
use tiri_core::shared::vis::{VIS_CSTYLE, VIS_NL, VIS_OCTAL, VIS_TAB};
use tiri_core::text::utf8::utf8_stravis_cstring;
use tiri_core::tmux::{check_name, clean_name_cstring};
use tiri_core::window::winlinks_minmax;

pub const NEW_SESSION_TEMPLATE: &std::ffi::CStr = c"#{session_name}:";
pub static cmd_new_session_entry: cmd_entry = {
    cmd_entry {
        name: c"new-session",
        alias: Some(c"new"),
        args: args_parse {
            template: c"Ac:dDe:EF:f:n:Ps:t:x:Xy:",
            lower: 0 as ::core::ffi::c_int,
            upper: -(1 as ::core::ffi::c_int),
            cb: None,
        },
        usage: c"[-AdDEPX] [-c start-directory] [-e environment] [-F format] [-f flags] [-n window-name] [-s session-name] [-t target-session] [-x width] [-y height] [shell-command [argument ...]]",
        source: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        target: cmd_entry_flag {
            flag: b't',
            type_0: CMD_FIND_SESSION,
            flags: CMD_FIND_CANFAIL,
        },
        flags: CMD_STARTSERVER,
        exec: Some(|cmd, ctx, client, _, target, _, event| {
            Box::pin(cmd_new_session_exec(cmd, ctx, client, target, event))
        }),
    }
};
pub static cmd_has_session_entry: cmd_entry = {
    cmd_entry {
        name: c"has-session",
        alias: Some(c"has"),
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
            Box::pin(cmd_new_session_exec(cmd, ctx, client, target, event))
        }),
    }
};
async fn cmd_new_session_exec(
    self_0: &cmd,
    cmd_ctx: &mut Context,
    execution_client: &mut ClientWeak,
    command_target: &Target,
    on_event: &mut invocation::HandleEvent<'_>,
) -> ExecOutcome {
    let queue_client = execution_client.upgrade();
    let mut queue_client_ptr: Option<ClientRef> = queue_client.clone();
    let mut current_block: u64;
    let args = cmd_get_args(self_0);
    let target = command_target.clone();
    let c_owner = execution_client.upgrade();
    let mut c: Option<ClientRef> = c_owner.clone();
    let mut s: Option<SessionRef> = None;
    let mut as_0: Option<SessionRef> = None;
    let mut groupwith: Option<SessionRef> = None;
    let mut groupwith_owner = None;
    let mut env: Option<Box<environ>> = None;
    let mut oo: Option<options> = None;
    let mut tio: Option<termios> = None;
    let mut sg = tiri_core::refbox::Weak::new();
    let mut group: Option<&CStr> = None;
    let mut cwd: Option<CString> = None;
    let mut wname_owned: Option<CString> = None;
    let mut sname_owned: Option<CString> = None;
    let mut prefix: Option<CString> = None;
    let mut detached: ::core::ffi::c_int = 0;
    let mut already_attached: ::core::ffi::c_int = 0;
    let mut is_control: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    let mut sx: u_int = 0;
    let mut sy: u_int = 0;
    let mut dsx: u_int = 0;
    let mut dsy: u_int = 0;
    let mut count: u_int = args_count(args);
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
    let mut retval: ExecOutcome = ExecOutcome::ok();
    let mut fs: cmd_find_state = cmd_find_state {
        flags: 0,
        s: Default::default(),
        wl: Default::default(),
        w: Default::default(),
        wp: Default::default(),
        idx: 0,
    };
    if std::ptr::eq(cmd_get_entry(self_0), &cmd_has_session_entry) {
        return ExecOutcome::ok();
    }
    if args_has(args, 't' as i32 as u_char) != 0
        && (count != 0 as u_int || args_has(args, 'n' as i32 as u_char) != 0)
    {
        invocation::error(self_0, execution_client, |out| {
            out.write_all(b"command or window name given with target")
        });
        return ExecOutcome::err();
    }
    let cf = invocation::format(self_0, cmd_ctx, execution_client);
    if let Some(tmp) = args_get(args, 'n' as i32 as u_char) {
        let ename = format_single_cstring(
            Some(&cf),
            tmp,
            c.as_ref(),
            None,
            (tiri_core::refbox::Weak::new()).clone(),
            None,
        );
        if !check_name(&ename) {
            invocation::error(self_0, execution_client, |out| {
                out.write_all(b"invalid window name: ")?;
                out.write_all(ename.as_bytes())
            });
            return ExecOutcome::err();
        }
        wname_owned = Some(
            clean_name_cstring(ename.as_c_str(), 0).expect("check_name validated the window name"),
        );
    }
    if let Some(tmp) = args_get(args, 's' as i32 as u_char) {
        let ename = format_single_cstring(
            Some(&cf),
            tmp,
            c.as_ref(),
            None,
            (tiri_core::refbox::Weak::new()).clone(),
            None,
        );
        if !check_name(&ename) {
            invocation::error(self_0, execution_client, |out| {
                out.write_all(b"invalid session name: ")?;
                out.write_all(ename.as_bytes())
            });
            current_block = 5193972633326621385;
        } else {
            sname_owned = Some(
                clean_name_cstring(ename.as_c_str(), 0)
                    .expect("check_name validated the session name"),
            );
            current_block = 10043043949733653460;
        }
    } else {
        current_block = 10043043949733653460;
    }
    if current_block == 10043043949733653460 {
        if args_has(args, 'A' as i32 as u_char) != 0 {
            if let Some(sname) = sname_owned.as_deref() {
                as_0 = tiri_core::session::sessions::find(sname);
            } else {
                as_0 = target.session_handle();
            }
            if let Some(as_0_value) = as_0.as_ref() {
                retval = cmd_attach_session(
                    self_0,
                    cmd_ctx,
                    execution_client,
                    Some(&*(as_0_value.name())),
                    args_has(args, 'D' as i32 as u_char),
                    args_has(args, 'X' as i32 as u_char),
                    0 as ::core::ffi::c_int,
                    args_get(args, 'c' as i32 as u_char),
                    args_has(args, 'E' as i32 as u_char),
                    args_get(args, 'f' as i32 as u_char),
                );
                return retval;
            }
        }
        if sname_owned
            .as_deref()
            .is_some_and(|sname| tiri_core::session::sessions::find(sname).is_some())
        {
            invocation::error(self_0, execution_client, |out| {
                out.write_all(b"duplicate session: ")?;
                write_cstr(out, sname_owned.as_deref())
            });
        } else {
            group = args_get(args, 't' as i32 as u_char);
            if let Some(group) = group {
                groupwith_owner = target.s.upgrade();
                groupwith = groupwith_owner.clone();
                if groupwith.is_none() {
                    sg = session_groups::find(group);
                } else {
                    sg = tiri_core::session::session_groups::for_session(
                        &groupwith
                            .as_ref()
                            .map_or_else(std::rc::Weak::new, std::rc::Rc::downgrade),
                    );
                }
                if sg.is_alive() {
                    prefix = Some(tiri_core::session::session_group_name(&sg));
                    current_block = 6717214610478484138;
                } else if let Some(groupwith_value) = groupwith.as_ref() {
                    prefix = Some(groupwith_value.name().clone());
                    current_block = 6717214610478484138;
                } else if !check_name(group) {
                    invocation::error(self_0, execution_client, |out| {
                        out.write_all(b"invalid session group name: ")?;
                        write_cstr(out, group)
                    });
                    current_block = 5193972633326621385;
                } else {
                    prefix = Some(utf8_stravis_cstring(
                        group,
                        VIS_OCTAL | VIS_CSTYLE | VIS_TAB | VIS_NL,
                    ));
                    current_block = 6717214610478484138;
                }
            } else {
                current_block = 6717214610478484138;
            }
            match current_block {
                5193972633326621385 => {}
                _ => {
                    detached = args_has(args, 'd' as i32 as u_char);
                    match &c {
                        None => detached = 1 as ::core::ffi::c_int,
                        Some(client) if client.flags() & CLIENT_CONTROL as uint64_t != 0 => {
                            is_control = 1 as ::core::ffi::c_int;
                        }
                        Some(_) => {}
                    }
                    already_attached = 0 as ::core::ffi::c_int;
                    if c.as_ref()
                        .is_some_and(|client| client.attached_session().upgrade().is_some())
                    {
                        already_attached = 1 as ::core::ffi::c_int;
                    }
                    if let Some(tmp) = args_get(args, 'c' as i32 as u_char) {
                        cwd = Some(format_single_cstring(
                            Some(&cf),
                            tmp,
                            c.as_ref(),
                            None,
                            (tiri_core::refbox::Weak::new()).clone(),
                            None,
                        ));
                    } else {
                        cwd = ClientRef::working_directory(c.as_ref(), None);
                    }
                    if detached == 0
                        && already_attached == 0
                        && c.as_ref().expect("live client").has_input_fd()
                        && !c.as_ref().expect("live client").flags() & CLIENT_CONTROL as uint64_t
                            != 0
                    {
                        if queue_client_ptr.as_ref().expect("live client").is_nested() {
                            invocation::error(self_0, execution_client, |out| {
                                out.write_all(
                                    b"sessions should be nested with care, unset $TMUX to force",
                                )
                            });
                            current_block = 5193972633326621385;
                        } else {
                            tio = Some(c.as_ref().expect("live client").capture_termios());
                            current_block = 6545907279487748450;
                        }
                    } else {
                        tio = None;
                        current_block = 6545907279487748450;
                    }
                    match current_block {
                        5193972633326621385 => {}
                        _ => {
                            if detached == 0 && already_attached == 0 {
                                if let Err(open_error) =
                                    (c_owner.as_ref().expect("terminal client")).open_terminal()
                                {
                                    invocation::error(self_0, execution_client, |out| {
                                        out.write_all(b"open terminal failed: ")?;
                                        out.write_all(open_error.as_bytes())
                                    });
                                    current_block = 5193972633326621385;
                                } else {
                                    current_block = 5181772461570869434;
                                }
                            } else {
                                current_block = 5181772461570869434;
                            }
                            match current_block {
                                5193972633326621385 => {}
                                _ => {
                                    if args_has(args, 'x' as i32 as u_char) != 0 {
                                        let tmp = args_get(args, 'x' as i32 as u_char)
                                            .expect("-x has a value");
                                        if tmp == c"-" {
                                            if let Some(c_value) = c.as_ref() {
                                                dsx = c_value.terminal_size().0;
                                            } else {
                                                dsx = 80 as u_int;
                                            }
                                            current_block = 5873035170358615968;
                                        } else {
                                            let parsed = strtonum(
                                                tmp,
                                                1 as ::core::ffi::c_longlong,
                                                USHRT_MAX as ::core::ffi::c_longlong,
                                            );
                                            dsx = parsed.unwrap_or(0) as u_int;
                                            if let Err(errstr) = parsed {
                                                invocation::error(self_0, execution_client, |out| {
                                                    out.write_all(b"width ")?;
                                                    write_cstr(out, errstr)
                                                });
                                                current_block = 5193972633326621385;
                                            } else {
                                                current_block = 5873035170358615968;
                                            }
                                        }
                                    } else {
                                        dsx = 80 as u_int;
                                        current_block = 5873035170358615968;
                                    }
                                    match current_block {
                                        5193972633326621385 => {}
                                        _ => {
                                            if args_has(args, 'y' as i32 as u_char) != 0 {
                                                let tmp = args_get(args, 'y' as i32 as u_char)
                                                    .expect("-y has a value");
                                                if tmp == c"-" {
                                                    if let Some(c_value) = c.as_ref() {
                                                        dsy = c_value.terminal_size().1;
                                                    } else {
                                                        dsy = 24 as u_int;
                                                    }
                                                    current_block = 15855550149339537395;
                                                } else {
                                                    let parsed = strtonum(
                                                        tmp,
                                                        1 as ::core::ffi::c_longlong,
                                                        USHRT_MAX as ::core::ffi::c_longlong,
                                                    );
                                                    dsy = parsed.unwrap_or(0) as u_int;
                                                    if let Err(errstr) = parsed {
                                                        invocation::error(self_0, execution_client, |out| {
                                                            out.write_all(b"height ")?;
                                                            write_cstr(out, errstr)
                                                        });
                                                        current_block = 5193972633326621385;
                                                    } else {
                                                        current_block = 15855550149339537395;
                                                    }
                                                }
                                            } else {
                                                dsy = 24 as u_int;
                                                current_block = 15855550149339537395;
                                            }
                                            match current_block {
                                                5193972633326621385 => {}
                                                _ => {
                                                    if detached == 0 && is_control == 0 {
                                                        sx = c
                                                            .as_ref()
                                                            .expect("live client")
                                                            .terminal_size()
                                                            .0;
                                                        sy = c
                                                            .as_ref()
                                                            .expect("live client")
                                                            .terminal_size()
                                                            .1;
                                                        if sy > 0 as u_int
                                                            && OptionsScope::GlobalSession
                                                                .with_local(|oo| {
                                                                    options_get_number(
                                                                        oo, c"status",
                                                                    )
                                                                })
                                                                != 0
                                                        {
                                                            sy = sy.wrapping_sub(1);
                                                        }
                                                    } else {
                                                        let default_size =
                                                            OptionsScope::GlobalSession.with_local(
                                                                |oo| {
                                                                    options_get_string(
                                                                        oo,
                                                                        c"default-size",
                                                                    )
                                                                },
                                                            );
                                                        if let Some(size) = scan_u32_pair(
                                                            default_size.to_bytes(),
                                                            b"",
                                                            b"x",
                                                        ) {
                                                            (sx, sy) = size;
                                                            if args_has(args, 'x' as i32 as u_char)
                                                                != 0
                                                            {
                                                                sx = dsx;
                                                            }
                                                            if args_has(args, 'y' as i32 as u_char)
                                                                != 0
                                                            {
                                                                sy = dsy;
                                                            }
                                                        } else {
                                                            sx = dsx;
                                                            sy = dsy;
                                                        }
                                                    }
                                                    if sx == 0 as u_int {
                                                        sx = 1 as u_int;
                                                    }
                                                    if sy == 0 as u_int {
                                                        sy = 1 as u_int;
                                                    }
                                                    oo = Some(tiri_core::options::options_create(Some(tiri_core::options::OptionsScope::GlobalSession)));
                                                    if args_has(args, 'x' as i32 as u_char) != 0
                                                        || args_has(args, 'y' as i32 as u_char) != 0
                                                    {
                                                        if args_has(args, 'x' as i32 as u_char) == 0
                                                        {
                                                            dsx = sx;
                                                        }
                                                        if args_has(args, 'y' as i32 as u_char) == 0
                                                        {
                                                            dsy = sy;
                                                        }
                                                        options_set_string(
                                                            oo.as_mut()
                                                                .expect("new session options"),
                                                            c"default-size",
                                                            0 as ::core::ffi::c_int,
                                                            |out| {
                                                                write!(
                                                                    out,
                                                                    "{}x{}",
                                                                    (dsx) as u32,
                                                                    (dsy) as u32
                                                                )
                                                            },
                                                        );
                                                    }
                                                    env = Some(environ_create());
                                                    if let Some(client) = c.as_ref().filter(|_| {
                                                        args_has(args, 'E' as i32 as u_char) == 0
                                                    }) {
                                                        let client_environment = client
                                                            .with_environment(|env| {
                                                                env.expect("client environment")
                                                                    .clone()
                                                            });
                                                        environ_update(
                                                            &OptionsScope::GlobalSession,
                                                            &client_environment,
                                                            env.as_deref_mut()
                                                                .expect("new environment"),
                                                        );
                                                    }
                                                    for av in
                                                        args_flag_values(args, 'e' as i32 as u_char)
                                                    {
                                                        environ_put(
                                                            env.as_deref_mut()
                                                                .expect("environment"),
                                                            av.as_string()
                                                                .expect("string argument"),
                                                            0 as ::core::ffi::c_int,
                                                        );
                                                    }
                                                    let session_owner = tiri_core::shared::session::SessionRef::create(prefix.as_deref(), sname_owned.as_deref(), cwd.as_deref().expect("client working directory is set at identify"), env.take()
                                                            .expect("new session environment"), oo.take(), tio.as_ref());
                                                    s = Some(session_owner.clone());
                                                    sc.format = Some(cf.clone());
                                                    sc.target_session = target.s.clone();
                                                    sc.s = std::rc::Rc::downgrade(&session_owner);
                                                    if detached == 0 {
                                                        sc.tc = c_owner.as_ref().map_or_else(
                                                            std::rc::Weak::new,
                                                            std::rc::Rc::downgrade,
                                                        );
                                                    }
                                                    sc.name = wname_owned.clone();
                                                    argv_owner = args_to_vector(args);
                                                    sc.argv = argv_owner;
                                                    sc.idx = -(1 as ::core::ffi::c_int);
                                                    sc.cwd = args_get(args, 'c' as i32 as u_char)
                                                        .map(CStr::to_owned);
                                                    sc.flags = 0 as ::core::ffi::c_int;
                                                    if let Err(cause) =
                                                        session_owner.spawn_window(&mut sc)
                                                    {
                                                        s.clone().expect("live session").destroy(
                                                            (0 as ::core::ffi::c_int) != 0,
                                                            c"cmd_new_session_exec",
                                                        );
                                                        invocation::error(self_0, execution_client, |out| {
                                                            out.write_all(
                                                                b"create window failed: ",
                                                            )?;
                                                            write_cstr(out, cause.as_c_str())
                                                        });
                                                    } else {
                                                        if let Some(group) = group {
                                                            if !sg.is_alive() {
                                                                if let Some(groupwith_value) =
                                                                    groupwith.as_ref()
                                                                {
                                                                    sg = session_groups::find_or_create(
                                                                        groupwith_value.name().as_c_str(),
                                                                    );
                                                                    session_group_add(
                                                                        &sg, groupwith_owner.as_ref().expect("retained group session"),
                                                                    );
                                                                } else {
                                                                    sg = session_groups::find_or_create(
                                                                        group,
                                                                    );
                                                                }
                                                            }
                                                            session_group_add(&sg, &session_owner);
                                                            session_group_synchronize_to(
                                                                &s.clone().expect("live session"),
                                                            );
                                                            s.clone()
                                                                .expect("live session")
                                                                .select_index(
                                                                    (s.as_ref()
                                                                        .expect("live session")
                                                                        .with_winlinks(|links| {
                                                                            winlinks_minmax(
                                                                                links, RB_NEGINF,
                                                                            )
                                                                        }))
                                                                    .try_borrow()
                                                                    .expect("live winlink")
                                                                    .idx,
                                                                );
                                                        }
                                                        events_fire_session(
                                                            c"session-created",
                                                            s.clone().expect("live session"),
                                                        );
                                                        if detached == 0 {
                                                            if args_has(args, 'f' as i32 as u_char)
                                                                != 0
                                                            {
                                                                c.clone()
                                                                    .expect("live client")
                                                                    .parse_flags(
                                                                        args_get(
                                                                            args,
                                                                            'f' as i32 as u_char,
                                                                        )
                                                                        .expect("-f has a value"),
                                                                    );
                                                            }
                                                            if already_attached == 0 {
                                                                if !c
                                                                    .as_ref()
                                                                    .expect("live client")
                                                                    .flags()
                                                                    & CLIENT_CONTROL as uint64_t
                                                                    != 0
                                                                {
                                                                    c.as_ref()
                                                                        .expect("live client")
                                                                        .send_ready();
                                                                }
                                                            } else if !c
                                                                .as_ref()
                                                                .expect("live client")
                                                                .attached_session()
                                                                .upgrade()
                                                                .is_none()
                                                            {
                                                                c.as_ref()
                                                                    .expect("live client")
                                                                    .remember_session();
                                                            }
                                                            c.clone()
                                                                .expect("live client")
                                                                .set_session(s.as_ref());
                                                            if !cmd_ctx.flags
                                                                & CMDQ_STATE_REPEAT
                                                                != 0
                                                            {
                                                                c.clone()
                                                                    .expect("live client")
                                                                    .set_key_table(None);
                                                            }
                                                        }
                                                        if args_has(args, 'P' as i32 as u_char) != 0
                                                        {
                                                            let template = args_get(
                                                                args,
                                                                'F' as i32 as u_char,
                                                            )
                                                            .unwrap_or(NEW_SESSION_TEMPLATE);
                                                            let cp = format_single_cstring(
                                                                Some(&cf),
                                                                template,
                                                                c.as_ref(),
                                                                s.as_ref(),
                                                                (s.as_ref()
                                                                    .expect("live session")
                                                                    .current_winlink())
                                                                .clone(),
                                                                None,
                                                            );
                                                            invocation::print(execution_client, |out| {
                                                                out.write_all(cp.as_bytes())
                                                            });
                                                        }
                                                        if detached == 0 {
                                                            c.as_ref()
                                                                .expect("live client")
                                                                .update_flags(
                                                                    CLIENT_ATTACHED as uint64_t,
                                                                    0,
                                                                );
                                                        }
                                                        if args_has(args, 'd' as i32 as u_char) == 0
                                                        {
                                                            cmd_ctx.current =
                                                                cmd_find_state::from_session(
                                                                    &s.clone()
                                                                        .expect("live session"),
                                                                    0 as ::core::ffi::c_int,
                                                                );
                                                        }
                                                        fs = cmd_find_state::from_session(
                                                            &s.clone().expect("live session"),
                                                            0 as ::core::ffi::c_int,
                                                        );
                                                        on_event(
                                                            cmd_ctx,
                                                            execution_client,
                                                            invocation::CommandEvent::Hook(
                                                                &fs,
                                                                c"after-new-session",
                                                            ),
                                                        );
                                                        if cfg_finished() {
                                                            cfg_show_causes(s.as_ref());
                                                        }
                                                        return ExecOutcome::ok();
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    ExecOutcome::err()
}
