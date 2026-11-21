use crate::arguments::{args_command_state, args_make_commands, args_make_commands_prepare};
use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use crate::cmd::parse::cmd_parse_error_uppercase_first;
use crate::shared::command::{
    CMD_FIND_CANFAIL, CMD_FIND_PANE, cmd, cmd_entry, cmd_entry_flag, cmd_list,
};
use std::ffi::{CStr, CString};
use std::future::Future;
use std::os::unix::process::ExitStatusExt;
use std::rc::{Rc, Weak};
use std::time::Duration;
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::{
    ARGS_PARSE_COMMANDS_OR_STRING, ARGS_PARSE_STRING, ArgsParseError, args, args_count, args_get,
    args_has, args_parse, args_parse_type, args_string,
};
use tiri_core::compat::strtod::strtod;
use tiri_core::format::bytes::{format_message_with, write_cstr};
use tiri_core::format::{format_add, format_expand_cstring};
use tiri_core::job::job_run;
use tiri_core::server_client::Client as _;
use tiri_core::session::Session;
use tiri_core::shared::abi::{time_t, u_char, u_int};
use tiri_core::shared::client::{ClientRef, ClientWeak};
use tiri_core::shared::event::Timer;
use tiri_core::shared::job::{JOB_NOWAIT, JOB_SHOWSTDERR, JobCompletion, job};
use tiri_core::shared::pane::window_pane;
use tiri_core::shared::session::SessionRef;
use tiri_core::shared::target::Target as cmd_find_state;
use tiri_core::status::status_message_set;
use tiri_core::tiri_buffer::{LineEnding, SegmentedBuf};
use tiri_core::window::Window as _;
use tiri_core::window_copy::{window_copy_add, window_view_mode};
use tiri_core::window_pane::WindowPane as _;
use tiri_core::winlink::winlink_window;

struct RunShellSession(Option<SessionRef>);

impl Drop for RunShellSession {
    fn drop(&mut self) {
        if let Some(session) = self.0.take() {
            session.release(c"run-shell");
        }
    }
}

pub static cmd_run_shell_entry: cmd_entry = {
    cmd_entry {
        name: c"run-shell",
        alias: Some(c"run"),
        args: args_parse {
            template: c"bd:Ct:Es:c:",
            lower: 0 as ::core::ffi::c_int,
            upper: -(1 as ::core::ffi::c_int),
            cb: Some(cmd_run_shell_args_parse),
        },
        usage: c"[-bCE] [-c start-directory] [-d delay] [-t target-pane] [shell-command [argument ...]]",
        source: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        target: cmd_entry_flag {
            flag: b't',
            type_0: CMD_FIND_PANE,
            flags: CMD_FIND_CANFAIL,
        },
        flags: 0 as ::core::ffi::c_int,
        exec: Some(|cmd, ctx, client, _, target, tc, event| {
            Box::pin(cmd_run_shell_exec(cmd, ctx, client, target, tc, event))
        }),
    }
};

fn cmd_run_shell_args_parse(args: &args, _idx: u_int) -> Result<args_parse_type, ArgsParseError> {
    if args_has(args, 'C' as i32 as u_char) != 0 {
        return Ok(ARGS_PARSE_COMMANDS_OR_STRING);
    }
    Ok(ARGS_PARSE_STRING)
}

fn cmd_run_shell_print(client: Option<&ClientRef>, wp_id: i32, flags: i32, msg: &CStr) {
    let mut pane = if wp_id != -1 {
        std::rc::Rc::<std::cell::RefCell<window_pane>>::find_by_id(wp_id as u32)
    } else {
        None
    };
    if pane.is_none() {
        if flags & JOB_NOWAIT == 0 {
            let mut evb = SegmentedBuf::from(msg.to_bytes().to_vec());
            ClientRef::print_to(client, true, &mut evb);
            return;
        }
        pane = client
            .and_then(|client| client.attached_session().upgrade())
            .and_then(|session| {
                winlink_window(&session.current_winlink())
                    .expect("live window")
                    .active_pane()
                    .upgrade()
            });
        if pane.is_none() {
            if let Some(find) = cmd_find_state::from_nothing(0) {
                pane = find.pane_handle();
            }
        }
    }
    let Some(pane) = pane else {
        return;
    };
    if !pane.is_mode(&window_view_mode) {
        pane.set_mode(None, &window_view_mode, None, None);
    }
    window_copy_add(&pane, 1, |out| write_cstr(out, Some(&*msg)));
}

fn cmd_run_shell_status_message(cmd: &CStr, suffix: &[u8], code: ::core::ffi::c_int) -> CString {
    let cmd = cmd.to_bytes();
    let code = code.to_string();
    let mut message = Vec::with_capacity(1 + cmd.len() + suffix.len() + code.len());
    message.push(b'\'');
    message.extend_from_slice(cmd);
    message.extend_from_slice(suffix);
    message.extend_from_slice(code.as_bytes());
    CString::new(message).expect("run-shell command and status text contain no NUL")
}

async fn cmd_run_shell_exec(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &mut ClientWeak,
    command_target: &Target,
    target_client: &ClientWeak,
    on_event: &mut invocation::HandleEvent<'_>,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let c_owner = execution_client.upgrade();
    let tc_owner = target_client.upgrade();
    let session = RunShellSession(command_target.session_handle());
    let pane_owner = command_target.pane_handle();
    let mut tv = Duration::ZERO;
    let wait: ::core::ffi::c_int =
        (args_has(args, 'b' as i32 as u_char) == 0) as ::core::ffi::c_int;
    let delay = match args_get(args, 'd' as i32 as u_char) {
        Some(delay) => {
            let (d, end) = strtod(delay);
            if !end.is_empty() {
                invocation::error(self_0, execution_client, |out| {
                    out.write_all(b"invalid delay time: ")?;
                    write_cstr(out, delay)
                });
                return ExecOutcome::err();
            }
            Some(d)
        }
        None if args_count(args) == 0 as u_int => {
            return ExecOutcome::ok();
        }
        None => None,
    };
    let cwd = if args_has(args, 'c' as i32 as u_char) != 0 {
        args_get(args, 'c' as i32 as u_char).map(|cwd| {
            invocation::format_single(
                self_0,
                cmd_ctx,
                execution_client,
                target_client,
                command_target,
                cwd,
            )
        })
    } else {
        ClientRef::working_directory(c_owner.as_ref(), session.0.as_ref())
    };
    let cwd = cwd.expect("shell working directory");
    let mut command = None;
    let mut prepared = None;
    if args_has(args, 'C' as i32 as u_char) == 0 {
        if let Some(cmd) = args_string(args, 0 as u_int) {
            let mut ft_owner = invocation::format_from_target(
                self_0,
                cmd_ctx,
                execution_client,
                target_client,
                command_target,
            );
            let ft = &mut *ft_owner;
            let mut i: u_int = 1;
            while i < args_count(args) {
                let key = format_message_with(|out| write!(out, "{}", i));
                format_add(ft, &key, |out| write_cstr(out, args_string(args, i)));
                i = i.wrapping_add(1);
            }
            command = Some(format_expand_cstring(ft, cmd));
            drop(ft_owner);
        }
    } else {
        prepared = Some(args_make_commands_prepare(
            self_0,
            cmd_ctx,
            execution_client,
            command_target,
            target_client,
            0 as u_int,
            None,
            wait,
            1 as ::core::ffi::c_int,
        ));
    }
    let pane_id = pane_owner
        .as_ref()
        .filter(|_| args_has(args, b't') != 0)
        .map_or(-1, |pane| pane.id() as i32);
    let (client, mut flags) = if wait != 0 {
        drop(tc_owner);
        (c_owner, 0)
    } else {
        drop(c_owner);
        (tc_owner, JOB_NOWAIT)
    };
    if args_has(args, b'E') != 0 {
        flags |= JOB_SHOWSTDERR;
    }
    drop(pane_owner);
    if let Some(d) = delay {
        if (0.0..time_t::MAX as f64).contains(&d) {
            tv = Duration::from_secs(d as u64)
                + Duration::from_micros((d.fract() * 1_000_000.0) as u64);
        }
    }
    let start = move |inv: Option<(&cmd, &ClientWeak)>| {
        if let Some(mut state) = prepared {
            return run_prepared_commands(&mut state, client.as_ref(), inv);
        }
        let Some(command) = command else {
            return RunShellTimer::None;
        };
        let job = job_run(
            Some(&command),
            &Vec::new(),
            None,
            session.0.as_ref(),
            Some(&cwd),
            None,
            None,
            None,
            flags,
            -1,
            -1,
        );
        if job.is_empty() {
            if let Some((cmd_ref, client)) = inv {
                invocation::error(cmd_ref, client, |out| {
                    out.write_all(b"failed to run command: ")?;
                    write_cstr(out, command.as_c_str())
                });
            } else {
                status_message_set(client.as_ref(), -1, 1, 0, 0, |out| {
                    out.write_all(b"failed to run command: ")?;
                    write_cstr(out, command.as_c_str())
                });
            }
            return RunShellTimer::None;
        }
        RunShellTimer::Job(
            job,
            Box::new(move |completion| {
                cmd_run_shell_callback(completion, &command, client.as_ref(), pane_id, flags);
                drop(session);
            }),
        )
    };
    if wait == 0 {
        tiri_core::reactor::background_timer(tv, move || {
            if let RunShellTimer::Job(job, callback) = start(None) {
                job.try_borrow_mut()
                    .expect("newly registered job")
                    .completecb = Some(callback);
            }
        })
        .expect("arm background run-shell delay");
        return ExecOutcome::ok();
    }
    cmd_run_shell_wait(self_0, cmd_ctx, execution_client, on_event, start, tv).await
}

enum RunShellTimer {
    None,
    Job(tiri_core::refbox::Weak<job>, Box<dyn FnOnce(JobCompletion)>),
    Commands(Rc<cmd_list>),
}

async fn cmd_run_shell_wait(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &mut ClientWeak,
    on_event: &mut invocation::HandleEvent<'_>,
    start: impl FnOnce(Option<(&cmd, &ClientWeak)>) -> RunShellTimer,
    delay: Duration,
) -> ExecOutcome {
    let (elapsed, delayed) = tiri_core::tiri_rt::oneshot::channel();
    let timer = Timer::new(delay, move || {
        let _ = elapsed.send(());
    })
    .expect("arm run-shell delay");
    on_event(cmd_ctx, execution_client, invocation::CommandEvent::Suspend);
    if delayed.await.is_none() {
        drop(start);
        return std::future::pending().await;
    }
    drop(timer);
    match start(Some((self_0, execution_client))) {
        RunShellTimer::None => ExecOutcome::ok(),
        RunShellTimer::Commands(commands) => ExecOutcome::commands(commands),
        RunShellTimer::Job(job, callback) => {
            let (callback, completed) = cmd_run_shell_completion(callback);
            job.try_borrow_mut()
                .expect("newly registered job")
                .completecb = Some(Box::new(callback));
            drop(job);
            completed.await
        }
    }
}

fn cmd_run_shell_completion(
    report: impl FnOnce(JobCompletion),
) -> (
    impl FnOnce(JobCompletion),
    impl Future<Output = ExecOutcome>,
) {
    let (done, completed) = tiri_core::tiri_rt::oneshot::channel();
    let callback = move |completion| {
        if !done.is_closed() {
            report(completion);
            let _ = done.send(());
        }
    };
    (callback, async move {
        if completed.await.is_none() {
            return std::future::pending().await;
        }
        ExecOutcome::ok()
    })
}

fn run_prepared_commands(
    state: &mut args_command_state,
    c: Option<&ClientRef>,
    inv: Option<(&cmd, &ClientWeak)>,
) -> RunShellTimer {
    match args_make_commands(state, &Vec::new()) {
        Err(mut error) => {
            if inv.is_none() {
                cmd_parse_error_uppercase_first(&mut error);
            }
            let error = error.as_deref();
            if let Some((command, client)) = inv {
                invocation::error(command, client, |out| write_cstr(out, error));
            } else {
                status_message_set(
                    c,
                    -(1 as ::core::ffi::c_int),
                    1 as ::core::ffi::c_int,
                    0 as ::core::ffi::c_int,
                    0 as ::core::ffi::c_int,
                    |out| write_cstr(out, error),
                );
            }
        }
        Ok(commands) => {
            if inv.is_some() {
                return RunShellTimer::Commands(commands);
            }
            let client_weak = c.map_or_else(Weak::new, Rc::downgrade);
            crate::cmd::run::spawn(c, commands, Context::new(client_weak, None, None, 0));
        }
    }
    RunShellTimer::None
}

fn cmd_run_shell_callback(
    completion: JobCompletion,
    cmd: &CStr,
    client: Option<&ClientRef>,
    pane_id: i32,
    flags: i32,
) {
    let mut event = SegmentedBuf::from(completion.output);
    let mut msg: Option<CString> = None;
    let mut retcode: ::core::ffi::c_int = 0;
    while let Some(mut line) = event.read_line(LineEnding::Lf) {
        line.push(0);
        cmd_run_shell_print(
            client,
            pane_id,
            flags,
            CStr::from_bytes_until_nul(&line).expect("read line is NUL terminated"),
        );
    }
    if !event.is_empty() {
        let mut partial_line = event.make_contiguous().to_vec();
        partial_line.push(0);
        cmd_run_shell_print(
            client,
            pane_id,
            flags,
            CStr::from_bytes_until_nul(&partial_line).expect("partial line is NUL terminated"),
        );
    }
    if let Some(code) = completion.status.code() {
        retcode = code;
        if retcode != 0 as ::core::ffi::c_int {
            msg = Some(cmd_run_shell_status_message(cmd, b"' returned ", retcode));
        }
    } else if let Some(signal) = completion.status.signal() {
        retcode = signal;
        msg = Some(cmd_run_shell_status_message(
            cmd,
            b"' terminated by signal ",
            retcode,
        ));
        retcode += 128 as ::core::ffi::c_int;
    }
    if let Some(msg) = msg.as_ref() {
        cmd_run_shell_print(client, pane_id, flags, msg);
    }
    if flags & JOB_NOWAIT == 0 {
        if let Some(client) = client {
            if client.attached_session().upgrade().is_none() {
                client.set_return_value(retcode);
            }
        }
    }
}

#[cfg(test)]
mod run_shell_tests {
    use super::{
        ClientRef, Duration, ExitStatusExt, JobCompletion, Rc,
        RunShellTimer, Weak, cmd_run_shell_callback, cmd_run_shell_completion,
        cmd_run_shell_wait,
    };
    use crate::cmd::invocation::ExecOutcome;
    use crate::cmd::run::test_harness::spawn_invocation;
    use std::cell::Cell;
    use std::process::ExitStatus;
    use std::time::Instant;
    use tiri_core::reactor::running_server_command;
    use tiri_core::server_client::Client as _;
    use tiri_core::server_client::queue_test_clients as clients;
    use tiri_core::server_client::queue_test_clients::return_value;
    use tiri_core::shared::client::CLIENT_DEAD;

    fn append_flag(owner: Option<&ClientRef>) -> Rc<Cell<bool>> {
        let ran = Rc::new(Cell::new(false));
        let flag = ran.clone();
        spawn_invocation(owner, move |_, _, _, _, _, _, _| {
            Box::pin(async move {
                flag.set(true);
                ExecOutcome::ok()
            })
        });
        ran
    }

    fn append_job_wait(
        runtime: &mut tiri_core::reactor::TestRuntime,
        owner: &ClientRef,
        client: ClientRef,
    ) -> (Weak<()>, impl FnOnce(JobCompletion)) {
        let (done, completed) = cmd_run_shell_completion(move |outcome| {
            cmd_run_shell_callback(outcome, c"true", Some(&client), -1, 0)
        });
        let item = spawn_invocation(
            Some(owner),
            move |_, cmd_ctx, execution_client, _, _, _, on_event| {
                Box::pin(async move {
                    on_event(
                        cmd_ctx,
                        execution_client,
                        crate::cmd::invocation::CommandEvent::Suspend,
                    );
                    completed.await
                })
            },
        );
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        (item, done)
    }

    fn exited(code: i32) -> JobCompletion {
        JobCompletion {
            status: ExitStatus::from_raw(code << 8),
            output: Vec::new(),
        }
    }

    #[test]
    fn a_zero_delay_runs_the_timer_body_one_runtime_turn_later() {
        tiri_core::actions::install(&crate::ENGINE);
        let mut runtime = tiri_core::reactor::TestRuntime::new().unwrap();
        {
            let head = spawn_invocation(None, |cmd_ref, cmd_ctx, execution_client, _, _, _, on_event| {
                Box::pin(cmd_run_shell_wait(
                    cmd_ref,
                    cmd_ctx, execution_client, on_event,
                    |_| RunShellTimer::None,
                    Duration::ZERO,
                ))
            });
            let ran = append_flag(None);
            runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
            assert!(running_server_command().is_none(), "the head is suspended");
            runtime.poll(Some(Duration::ZERO)).unwrap();
            assert!(running_server_command().is_none());
            assert!(head.upgrade().is_none());
            assert!(ran.get());
        }
        drop(runtime);
    }

    #[test]
    fn a_delay_resumes_at_its_deadline() {
        tiri_core::actions::install(&crate::ENGINE);
        let mut runtime = tiri_core::reactor::TestRuntime::new().unwrap();
        {
            let delay = Duration::from_millis(50);
            let start = Instant::now();
            let head = spawn_invocation(None, move |cmd_ref, cmd_ctx, execution_client, _, _, _, on_event| {
                Box::pin(cmd_run_shell_wait(
                    cmd_ref,
                    cmd_ctx, execution_client, on_event,
                    |_| RunShellTimer::None,
                    delay,
                ))
            });
            runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
            runtime.poll(Some(Duration::ZERO)).unwrap();
            assert!(running_server_command().is_none());
            while head.upgrade().is_some() {
                assert!(start.elapsed() < Duration::from_secs(5));
                runtime.poll(Some(Duration::from_millis(100))).unwrap();
                runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
            }
            assert!(start.elapsed() >= delay);
            assert!(running_server_command().is_none());
            runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
            assert!(head.upgrade().is_none());
        }
        drop(runtime);
    }

    #[test]
    fn dropping_the_item_during_the_delay_cancels_the_timer() {
        tiri_core::actions::install(&crate::ENGINE);
        let mut runtime = tiri_core::reactor::TestRuntime::new().unwrap();
        {
            let owner = clients::with_queue();
            let other = clients::with_queue();
            let captured = other.clone();
            let head = spawn_invocation(Some(&owner), move |cmd_ref, cmd_ctx, execution_client, _, _, _, on_event| {
                Box::pin(cmd_run_shell_wait(
                    cmd_ref,
                    cmd_ctx, execution_client, on_event,
                    move |_| {
                        drop(captured);
                        RunShellTimer::None
                    },
                    Duration::from_secs(3600),
                ))
            });
            runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
            assert!(head.upgrade().is_some());
            drop(owner);
            assert!(head.upgrade().is_none());
            assert_eq!(Rc::strong_count(&other), 1, "the data is released");
            let start = Instant::now();
            runtime.poll(Some(Duration::from_secs(2))).unwrap();
            assert!(start.elapsed() < Duration::from_secs(1));
        }
        drop(runtime);
    }

    #[test]
    fn job_completion_reports_before_the_queue_resumes() {
        tiri_core::actions::install(&crate::ENGINE);
        let mut runtime = tiri_core::reactor::TestRuntime::new().unwrap();
        let owner = clients::with_queue();
        owner.set_return_value(7);
        let (head, done) = append_job_wait(&mut runtime, &owner, owner.clone());
        let ran = append_flag(Some(&owner));
        assert!(head.upgrade().is_some());
        done(exited(0));
        assert_eq!(return_value(&owner), 0);
        assert!(head.upgrade().is_some() && !ran.get());
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert_eq!(return_value(&owner), 0);
        assert!(head.upgrade().is_none());
        assert!(ran.get());
    }

    #[test]
    fn a_lost_client_is_freed_once_its_job_completes() {
        tiri_core::actions::install(&crate::ENGINE);
        let mut runtime = tiri_core::reactor::TestRuntime::new().unwrap();
        let owner = clients::with_queue();
        let (head, done) = append_job_wait(&mut runtime, &owner, owner.clone());
        owner.update_flags(CLIENT_DEAD as u64, 0);
        let client = Rc::downgrade(&owner);
        drop(owner);
        assert!(client.upgrade().is_some());
        done(exited(0));
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(client.upgrade().is_none());
        assert!(head.upgrade().is_none());
    }

    #[test]
    fn a_job_freed_unfinished_releases_the_data_and_parks() {
        tiri_core::actions::install(&crate::ENGINE);
        let mut runtime = tiri_core::reactor::TestRuntime::new().unwrap();
        let owner = clients::with_queue();
        let (head, done) = append_job_wait(&mut runtime, &owner, owner.clone());
        owner.update_flags(CLIENT_DEAD as u64, 0);
        let client = Rc::downgrade(&owner);
        drop(owner);
        assert!(client.upgrade().is_some());
        drop(done);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(client.upgrade().is_none());
        assert!(head.upgrade().is_none());
    }
}
