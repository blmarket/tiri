use crate::cmd::find::cmd_find_client;
use crate::cmd::invocation::{self, CommandEvent, ExecOutcome};
use crate::cmd::{cmd_get_args, cmd_get_entry, cmd_print_cstring};
use crate::shared::command::{
    CMD_AFTERHOOK, CMD_CLIENT_CANFAIL, CMD_CLIENT_CFLAG, CMD_CLIENT_TFLAG, CMDQ_STATE_CONTROL, cmd,
    cmd_list,
};
use std::ffi::CString;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use tiri_core::actions::Target;
use tiri_core::actions::{CmdFailed, CmdResult, Context, ProgramRef};
use tiri_core::arguments::args_get;
use tiri_core::cfg::cfg_finished;
use tiri_core::control::next_control_guard_stamp;
use tiri_core::format::bytes::{format_message_with, write_cstr};
use tiri_core::key_string::key_string_format;
use tiri_core::log::{log_bytes, log_debug, log_get_level};
use tiri_core::reactor::ServerCommand;
use tiri_core::server::server_add_message;
use tiri_core::server_client::Client as _;
use tiri_core::shared::abi::{__uid_t, uid_t};
use tiri_core::shared::client::{ClientRef, ClientWeak};
use tiri_core::shared::key::{KEYC_NONE, key_code, key_event};
use tiri_core::tiri_sys::{user_id, user_name};

pub fn run(program: ProgramRef, mut context: Context) -> Pin<Box<dyn Future<Output = CmdResult>>> {
    if std::rc::Weak::ptr_eq(&context.client, &std::rc::Weak::new()) {
        context.flags |= tiri_core::actions::GLOBAL_HOOK_CONTEXT;
    }
    let any: Rc<dyn std::any::Any> = program;
    let list = any
        .downcast::<cmd_list>()
        .unwrap_or_else(|_| panic!("command program"));
    Box::pin(async move { run_list(&list, &mut context).await })
}

pub(crate) fn spawn(owner: Option<&ClientRef>, list: Rc<cmd_list>, context: Context) {
    tiri_core::reactor::enqueue(owner, async move {
        let _ = run(list, context).await;
    });
}

const MAX_RUN_DEPTH: u32 = 50;

thread_local! {
    static RUN_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

struct DepthGuard;

impl Drop for DepthGuard {
    fn drop(&mut self) {
        RUN_DEPTH.with(|depth| depth.set(depth.get() - 1));
    }
}

fn enter_run_depth() -> Option<DepthGuard> {
    RUN_DEPTH.with(|depth| {
        let current = depth.get();
        if current > MAX_RUN_DEPTH {
            return None;
        }
        depth.set(current + 1);
        Some(DepthGuard)
    })
}

pub(crate) fn run_list<'a>(
    list: &'a cmd_list,
    context: &'a mut Context,
) -> impl Future<Output = CmdResult> + 'a {
    let client = context.client.clone();
    let source = list
        .groups
        .first()
        .and_then(|group| group.first())
        .and_then(|cmd_ref| cmd_ref.file.clone().map(|file| (file, cmd_ref.line)));
    let mut inner = Box::pin(async move {
        let mut last: CmdResult = Ok(());
        for group in &list.groups {
            for cmd_ref in group {
                last = run_one(cmd_ref, context).await;
                if last.is_err() {
                    break;
                }
            }
        }
        last
    });
    std::future::poll_fn(move |cx| {
        let Some(_guard) = enter_run_depth() else {
            let client = client.upgrade();
            let source = source
                .as_ref()
                .filter(|_| client.is_none())
                .map(|(file, line)| (file.as_c_str(), *line));
            ClientRef::report_error(client.as_ref(), source, |out| {
                out.write_all(b"too many nested commands")
            });
            return std::task::Poll::Ready(Err(CmdFailed));
        };
        inner.as_mut().poll(cx)
    })
}

fn command_client_name(c: Option<&ClientRef>) -> CString {
    let Some(c) = c else {
        return c"<global>".to_owned();
    };
    let name = c.name();
    format_message_with(|out| {
        if let Some(name) = name.as_ref() {
            out.write_all(b"<")?;
            out.write_all(name.as_bytes())?;
            out.write_all(b">")
        } else {
            write!(out, "<{:p}>", std::ptr::from_ref(&**c))
        }
    })
}

fn add_command_message(c_owner: Option<&ClientRef>, event: Option<&key_event>, cmd_ref: &cmd) {
    let tmp = cmd_print_cstring(cmd_ref);
    if let Some(c_value) = c_owner {
        let uid: uid_t = c_value.peer_uid();
        let user: CString = if uid != (-1_i32) as uid_t && uid != user_id() {
            if let Some(name) = user_name(uid as __uid_t) {
                let name = name.to_bytes();
                let mut bytes = Vec::with_capacity(name.len() + 2);
                bytes.push(b'[');
                bytes.extend_from_slice(name);
                bytes.push(b']');
                CString::new(bytes).expect("passwd name is a C string")
            } else {
                c"[unknown]".to_owned()
            }
        } else {
            c"".to_owned()
        };
        let event_key = event.map_or(KEYC_NONE as key_code, |ev| ev.key);
        if c_value.attached_session().upgrade().is_some()
            && event_key != KEYC_NONE as ::core::ffi::c_ulong as key_code
        {
            let key = key_string_format(event_key, false);
            server_add_message(|out| {
                write_cstr(out, c_value.name().as_deref())?;
                write_cstr(out, &*user)?;
                out.write_all(b" key ")?;
                write_cstr(out, &*key)?;
                out.write_all(b": ")?;
                write_cstr(out, &*tmp)
            });
        } else {
            server_add_message(|out| {
                write_cstr(out, c_value.name().as_deref())?;
                write_cstr(out, &*user)?;
                out.write_all(b" command: ")?;
                write_cstr(out, &*tmp)
            });
        }
    } else {
        server_add_message(|out| {
            out.write_all(b"command: ")?;
            write_cstr(out, &*tmp)
        });
    }
}

async fn run_one(cmd_ref: &cmd, context: &mut Context) -> CmdResult {
    let exec = cmd_get_entry(cmd_ref)
        .exec
        .expect("non-null function pointer");
    run_with_exec(cmd_ref, context, exec).await
}

pub(crate) async fn run_with_exec<F>(cmd_ref: &cmd, context: &mut Context, exec: F) -> CmdResult
where
    F: for<'a> FnOnce(
        &'a cmd,
        &'a mut tiri_core::actions::Context,
        &'a mut tiri_core::shared::client::ClientWeak,
        &'a tiri_core::actions::Target,
        &'a tiri_core::actions::Target,
        &'a tiri_core::shared::client::ClientWeak,
        &'a mut crate::cmd::invocation::HandleEvent<'a>,
    ) -> Pin<Box<dyn Future<Output = ExecOutcome> + 'a>>,
{
    let saved_client = context.client.upgrade();
    let client_freed =
        saved_client.is_none() && !std::rc::Weak::ptr_eq(&context.client, &std::rc::Weak::new());
    if client_freed || saved_client.as_ref().is_some_and(|c| c.is_dead()) {
        return Err(CmdFailed);
    }
    if cfg_finished() {
        add_command_message(saved_client.as_ref(), context.event.as_ref(), cmd_ref);
    }
    if log_get_level() > 1 {
        let name = command_client_name(saved_client.as_ref());
        let tmp = cmd_print_cstring(cmd_ref);
        log_debug(format_args!(
            "cmdq_fire_command {}: {}",
            log_bytes(name.as_bytes()),
            log_bytes(tmp.as_bytes())
        ));
    }
    drop(saved_client);

    let guard_stamp = next_control_guard_stamp();
    let control_flags = i32::from(context.flags & CMDQ_STATE_CONTROL != 0);
    let suspended = std::cell::Cell::new(false);
    let mut was_parked = false;
    let mut hooks = Vec::new();
    let mut client = context.client.clone();
    let track = |ctx: &Context, client: &ClientWeak, suspended| {
        (ctx.flags & tiri_core::actions::GLOBAL_HOOK_CONTEXT != 0).then(|| {
            ServerCommand::track(invocation::hook_context(cmd_ref, ctx, client), suspended)
        })
    };
    let mut server_command = track(context, &client, false);
    invocation::guard(&client, c"begin", guard_stamp, control_flags);
    if client.upgrade().is_none() {
        let lent = cmd_find_client(Some((cmd_ref, &client)), None, 1);
        client = lent.as_ref().map_or_else(ClientWeak::new, Rc::downgrade);
        server_command = track(context, &client, false);
    }

    let entry = cmd_get_entry(cmd_ref);
    let quiet = i32::from(entry.flags & CMD_CLIENT_CANFAIL != 0);
    let flag = if entry.flags & CMD_CLIENT_CFLAG != 0 {
        Some(b'c')
    } else if entry.flags & CMD_CLIENT_TFLAG != 0 {
        Some(b't')
    } else {
        None
    };
    let tc = cmd_find_client(
        Some((cmd_ref, &client)),
        flag.and_then(|f| args_get(cmd_get_args(cmd_ref), f)),
        if flag.is_some() { quiet } else { 1 },
    );
    let missing = flag.is_some() && quiet == 0 && tc.is_none();
    let target_client = tc.as_ref().map_or_else(ClientWeak::new, Rc::downgrade);
    drop(tc);
    let targets = if missing {
        Err(CmdFailed)
    } else {
        invocation::find_flag(cmd_ref, context, &client, &target_client, &entry.source).and_then(
            |source| {
                invocation::find_flag(cmd_ref, context, &client, &target_client, &entry.target)
                    .map(|target| (source, target))
            },
        )
    };
    let after_hook = |hooks: &mut Vec<_>, ctx: &Context, client: &ClientWeak, target: &Target| {
        if entry.flags & CMD_AFTERHOOK != 0 {
            if let Some(fs) = invocation::hook_target(ctx, target, client) {
                let name = format_message_with(|out| {
                    out.write_all(b"after-")?;
                    write_cstr(out, entry.name)
                });
                invocation::collect_hook(hooks, cmd_ref, ctx, client, Some(&fs), &name);
            }
        }
    };
    let (outcome, target) = match targets {
        Ok((source, target)) => {
            let mut handle_event =
                |ctx: &Context, client: &mut ClientWeak, event: CommandEvent<'_>| match event {
                    CommandEvent::Hook(fs, name) => {
                        invocation::collect_hook(
                            &mut hooks,
                            cmd_ref,
                            ctx,
                            client,
                            Some(fs),
                            name,
                        );
                    }
                    CommandEvent::Suspend => {
                        debug_assert!(!suspended.get(), "command suspended twice");
                        after_hook(&mut hooks, ctx, client, &target);
                        *client = ctx.client.clone();
                        invocation::guard(client, c"end", guard_stamp, control_flags);
                        suspended.set(true);
                        server_command = track(ctx, client, true);
                    }
                };
            let outcome = {
                let mut future = exec(
                    cmd_ref,
                    context,
                    &mut client,
                    &source,
                    &target,
                    &target_client,
                    &mut handle_event,
                );
                std::future::poll_fn(|cx| {
                    let poll = future.as_mut().poll(cx);
                    was_parked |= poll.is_pending() && suspended.get();
                    poll
                })
                .await
            };
            (outcome, target)
        }
        Err(CmdFailed) => (ExecOutcome::err(), Target::default()),
    };
    if !suspended.get() {
        if outcome.result.is_err() {
            let fs = invocation::hook_target(context, &target, &context.client);
            invocation::collect_hook(
                &mut hooks,
                cmd_ref,
                context,
                &context.client,
                fs.as_ref(),
                c"command-error",
            );
            invocation::guard(&context.client, c"error", guard_stamp, control_flags);
        } else {
            after_hook(&mut hooks, context, &client, &target);
            invocation::guard(&context.client, c"end", guard_stamp, control_flags);
        }
    }
    drop(server_command);

    let run_hooks = async move {
        for (program, hook_ctx) in hooks {
            let _ = run(program, hook_ctx).await;
        }
    };
    let run_tail = async {
        if let Some(tail) = outcome.tail {
            let prev = std::mem::replace(&mut context.client, client);
            tail(context).await;
            context.client = prev;
        }
    };
    if was_parked {
        run_tail.await;
        run_hooks.await;
    } else {
        run_hooks.await;
        run_tail.await;
    }
    if suspended.get() {
        Ok(())
    } else {
        outcome.result
    }
}

#[cfg(test)]
pub(crate) mod test_harness {
    use super::{ExecOutcome, Future, Pin, Rc, run_with_exec};
    use crate::shared::command::{CMD_FIND_PANE, cmd, cmd_entry, cmd_entry_flag};
    use tiri_core::actions::Context;
    use tiri_core::arguments::{args_create, args_parse};
    use tiri_core::reactor::enqueue;
    use tiri_core::shared::client::ClientRef;

    fn dummy_exec<'a>(
        _cmd: &'a cmd,
        _: &'a mut tiri_core::actions::Context,
        _: &'a mut tiri_core::shared::client::ClientWeak,
        _: &'a tiri_core::actions::Target,
        _: &'a tiri_core::actions::Target,
        _: &'a tiri_core::shared::client::ClientWeak,
        _: &'a mut crate::cmd::invocation::HandleEvent<'a>,
    ) -> Pin<Box<dyn Future<Output = ExecOutcome> + 'a>> {
        Box::pin(async { ExecOutcome::ok() })
    }

    static TEST_ENTRY: cmd_entry = cmd_entry {
        name: c"test-cmd",
        alias: None,
        args: args_parse {
            template: c"",
            lower: 0,
            upper: 0,
            cb: None,
        },
        usage: c"",
        source: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        target: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        flags: 0,
        exec: Some(dummy_exec),
    };

    pub(crate) fn dummy_cmd() -> cmd {
        cmd {
            entry: &TEST_ENTRY,
            args: args_create(),
            file: None,
            line: 0,
            parse_flags: 0,
        }
    }

    pub(crate) fn spawn_invocation<F>(owner: Option<&ClientRef>, exec: F) -> std::rc::Weak<()>
    where
        F: for<'a> FnOnce(
                &'a cmd,
                &'a mut tiri_core::actions::Context,
                &'a mut tiri_core::shared::client::ClientWeak,
                &'a tiri_core::actions::Target,
                &'a tiri_core::actions::Target,
                &'a tiri_core::shared::client::ClientWeak,
                &'a mut crate::cmd::invocation::HandleEvent<'a>,
            ) -> Pin<Box<dyn Future<Output = ExecOutcome> + 'a>>
            + 'static,
    {
        let head_guard = Rc::new(());
        let head = Rc::downgrade(&head_guard);
        let client = owner.map_or_else(std::rc::Weak::new, Rc::downgrade);
        let cmd_val = dummy_cmd();
        let flags = if owner.is_none() {
            tiri_core::actions::GLOBAL_HOOK_CONTEXT
        } else {
            0
        };
        let mut ctx = Context::new(client, None, None, flags);
        enqueue(owner, async move {
            let _head = head_guard;
            let _ = run_with_exec(&cmd_val, &mut ctx, exec).await;
        });
        head
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use super::test_harness::spawn_invocation;
    use crate::cmd::invocation::ExecOutcome;
    use crate::test_runtime::TestRuntime;
    use std::cell::{Cell, RefCell};
    use std::rc::{Rc, Weak};
    use tiri_core::reactor::running_server_command;

    pub(super) struct SetOnDrop(pub(super) Rc<Cell<bool>>);
    impl Drop for SetOnDrop {
        fn drop(&mut self) {
            self.0.set(true);
        }
    }

    pub(super) fn append_recording(
        trace: &Rc<RefCell<Vec<&'static str>>>,
        tag: &'static str,
    ) -> Weak<()> {
        let trace = trace.clone();
        spawn_invocation(None, move |_, _, _, _, _, _, _| {
            Box::pin(async move {
                trace.borrow_mut().push(tag);
                ExecOutcome::ok()
            })
        })
    }

    #[test]
    fn running_global_invocation_is_visible() {
        let mut runtime = TestRuntime::new().unwrap();
        let ran = Rc::new(Cell::new(false));
        let observed = ran.clone();
        let item = spawn_invocation(None, move |_, _, _, _, _, _, _| {
            Box::pin(async move {
                assert!(running_server_command().is_some());
                observed.set(true);
                ExecOutcome::ok()
            })
        });
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(ran.get());
        assert!(item.upgrade().is_none());
        assert!(running_server_command().is_none());
    }

    #[test]
    fn enqueue_during_exec_preserves_fifo_order() {
        let mut runtime = TestRuntime::new().unwrap();
        let trace = Rc::new(RefCell::new(Vec::new()));
        let inner_trace = trace.clone();
        let head = spawn_invocation(None, move |_, _, _, _, _, _, _| {
            Box::pin(async move {
                append_recording(&inner_trace, "inserted");
                assert!(inner_trace.borrow().is_empty());
                assert!(running_server_command().is_some());
                ExecOutcome::ok()
            })
        });
        let next = append_recording(&trace, "next");
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(head.upgrade().is_none());
        assert!(next.upgrade().is_none());
        assert_eq!(*trace.borrow(), ["next", "inserted"]);
    }
}

#[cfg(test)]
mod suspend_tests {
    use super::lifecycle_tests::{SetOnDrop, append_recording};
    use super::test_harness::spawn_invocation;
    use crate::cmd::invocation::ExecOutcome;
    use crate::test_runtime::TestRuntime;
    use std::cell::{Cell, RefCell};
    use std::future::Future;
    use std::rc::{Rc, Weak};
    use tiri_core::reactor::running_server_command;
    use tiri_core::tiri_rt::oneshot::channel;

    type Trace = Rc<RefCell<Vec<&'static str>>>;

    fn append_suspended(future: impl Future<Output = ()> + 'static) -> Weak<()> {
        spawn_invocation(
            None,
            move |_, cmd_ctx, execution_client, _, _, _, on_event| {
                Box::pin(async move {
                    on_event(
                        cmd_ctx,
                        execution_client,
                        crate::cmd::invocation::CommandEvent::Suspend,
                    );
                    future.await;
                    ExecOutcome::ok()
                })
            },
        )
    }

    #[test]
    fn send_schedules_the_body_and_following_commands() {
        let mut runtime = TestRuntime::new().unwrap();
        let trace: Trace = Default::default();
        let (tx, rx) = channel::<()>();
        let body = trace.clone();
        let head = append_suspended(async move {
            assert_eq!(rx.await, Some(()));
            body.borrow_mut().push("body");
        });
        let next = append_recording(&trace, "next");
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(trace.borrow().is_empty());
        tx.send(()).unwrap();
        assert!(trace.borrow().is_empty());
        assert!(head.upgrade().is_some());
        assert!(running_server_command().is_some());
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(head.upgrade().is_none());
        assert!(next.upgrade().is_none());
        assert_eq!(*trace.borrow(), ["body", "next"]);
    }

    #[test]
    fn send_during_exec_completes_in_the_same_pass() {
        let mut runtime = TestRuntime::new().unwrap();
        let trace: Trace = Default::default();
        let body = trace.clone();
        let head = spawn_invocation(
            None,
            move |_, cmd_ctx, execution_client, _, _, _, on_event| {
                Box::pin(async move {
                    let (tx, rx) = channel::<()>();
                    tx.send(()).unwrap();
                    assert!(body.borrow().is_empty());
                    on_event(
                        cmd_ctx,
                        execution_client,
                        crate::cmd::invocation::CommandEvent::Suspend,
                    );
                    assert_eq!(rx.await, Some(()));
                    body.borrow_mut().push("body");
                    ExecOutcome::ok()
                })
            },
        );
        let next = append_recording(&trace, "next");
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(head.upgrade().is_none());
        assert!(next.upgrade().is_none());
        assert_eq!(*trace.borrow(), ["body", "next"]);
    }

    #[test]
    fn suspended_hook_context_is_visible_between_wake_and_poll() {
        let mut runtime = TestRuntime::new().unwrap();
        let (tx, rx) = channel::<()>();
        let ran = Rc::new(Cell::new(false));
        let body = ran.clone();
        let head = spawn_invocation(
            None,
            move |_, cmd_ctx, execution_client, _, _, _, on_event| {
                Box::pin(async move {
                    on_event(
                        cmd_ctx,
                        execution_client,
                        crate::cmd::invocation::CommandEvent::Suspend,
                    );
                    assert!(running_server_command().is_none(), "first poll");
                    assert_eq!(rx.await, Some(()));
                    assert!(running_server_command().is_none(), "body");
                    let _ = cmd_ctx.flags;
                    body.set(true);
                    ExecOutcome::ok()
                })
            },
        );
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(running_server_command().is_none());
        tx.send(()).unwrap();
        assert!(!ran.get());
        assert!(head.upgrade().is_some());
        assert!(running_server_command().is_some());
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(ran.get());
        assert!(head.upgrade().is_none());
        assert!(running_server_command().is_none());
    }

    #[test]
    fn enqueue_from_a_suspended_body_waits_for_its_completion() {
        let mut runtime = TestRuntime::new().unwrap();
        let trace: Trace = Default::default();
        let body = trace.clone();
        let (tx, rx) = channel::<()>();
        let head = append_suspended(async move {
            append_recording(&body, "first");
            assert_eq!(rx.await, Some(()));
            append_recording(&body, "second");
            body.borrow_mut().push("body");
        });
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(trace.borrow().is_empty());
        tx.send(()).unwrap();
        assert!(trace.borrow().is_empty());
        assert!(head.upgrade().is_some());
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(head.upgrade().is_none());
        assert_eq!(*trace.borrow(), ["body", "first", "second"]);
    }

    #[test]
    fn runtime_shutdown_cancels_suspended_server_work() {
        let mut runtime = TestRuntime::new().unwrap();
        let trace: Trace = Default::default();
        let (tx, rx) = channel::<()>();
        let body = trace.clone();
        let released = Rc::new(Cell::new(false));
        let guard = SetOnDrop(released.clone());
        let head = append_suspended(async move {
            let _guard = guard;
            assert_eq!(rx.await, Some(()));
            body.borrow_mut().push("body");
        });
        let next = append_recording(&trace, "next");
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        drop(runtime);
        assert!(tx.send(()).is_err());
        assert!(released.get());
        assert!(head.upgrade().is_none());
        assert!(next.upgrade().is_none());
        assert!(trace.borrow().is_empty());
    }
}

#[cfg(test)]
mod client_queue_tests {
    use super::run_with_exec;
    use super::test_harness::{dummy_cmd, spawn_invocation};
    use crate::cmd::invocation::ExecOutcome;
    use crate::test_runtime::TestRuntime;
    use std::cell::RefCell;
    use std::rc::{Rc, Weak};
    use tiri_core::reactor::enqueue;
    use tiri_core::server_client::Client as _;
    use tiri_core::session::Session as _;
    use tiri_core::shared::client::{ClientRef, ClientWeak};

    struct TestWaiter {
        client: ClientWeak,
        done: tiri_core::tiri_rt::oneshot::Sender<Option<i32>>,
    }

    impl TestWaiter {
        fn pair(client: ClientWeak) -> (Self, impl std::future::Future<Output = Option<i32>>) {
            let (done, rx) = tiri_core::tiri_rt::oneshot::channel();
            let fut = async move {
                match rx.await {
                    Some(status) => status,
                    None => std::future::pending().await,
                }
            };
            (Self { client, done }, fut)
        }

        fn client(&self) -> Option<ClientRef> {
            self.client.upgrade()
        }

        fn is_cancelled(&self) -> bool {
            self.done.is_closed()
        }

        fn resume(self) {
            let _ = self.done.send(None);
        }

        fn finish(self, status: i32) {
            let _ = self.done.send(Some(status));
        }
    }

    type Slot = Rc<RefCell<Option<TestWaiter>>>;

    fn waiting(owner: Option<&ClientRef>, slot: &Slot) -> Weak<()> {
        let slot = slot.clone();
        let head_guard = Rc::new(());
        let head = Rc::downgrade(&head_guard);
        let client_weak = owner.map_or_else(Weak::new, Rc::downgrade);
        enqueue(owner, async move {
            let _head = head_guard;
            let (waiter, fut) = TestWaiter::pair(client_weak.clone());
            *slot.borrow_mut() = Some(waiter);
            if let Some(status) = fut.await {
                if let Some(c) = client_weak.upgrade() {
                    if c.attached_session().upgrade().is_none() {
                        c.set_return_value(status);
                    }
                }
            }
        });
        head
    }

    #[test]
    fn a_wake_from_another_client_schedules_the_body_after_that_exec_returns() {
        let mut runtime = TestRuntime::new().unwrap();
        let trace: Rc<RefCell<Vec<&'static str>>> = Default::default();
        let (tx, rx) = tiri_core::tiri_rt::oneshot::channel::<()>();
        let body = trace.clone();
        let head = spawn_invocation(
            None,
            move |_, cmd_ctx, execution_client, _, _, _, on_event| {
                Box::pin(async move {
                    on_event(
                        cmd_ctx,
                        execution_client,
                        crate::cmd::invocation::CommandEvent::Suspend,
                    );
                    assert_eq!(rx.await, Some(()));
                    body.borrow_mut().push("body");
                    ExecOutcome::ok()
                })
            },
        );
        let next_trace = trace.clone();
        let next = spawn_invocation(None, move |_, _, _, _, _, _, _| {
            Box::pin(async move {
                next_trace.borrow_mut().push("next");
                ExecOutcome::ok()
            })
        });
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        let owner = runtime.client();
        let exec = trace.clone();
        let sender = spawn_invocation(Some(&owner), move |_, _, _, _, _, _, _| {
            Box::pin(async move {
                tx.send(()).unwrap();
                exec.borrow_mut().push("sent");
                ExecOutcome::ok()
            })
        });
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(sender.upgrade().is_none());
        assert_eq!(*trace.borrow(), ["sent", "body", "next"]);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(head.upgrade().is_none());
        assert!(next.upgrade().is_none());
        assert_eq!(*trace.borrow(), ["sent", "body", "next"]);
    }

    #[test]
    fn a_clientless_item_records_no_client_while_exec_sees_the_lent_one() {
        let mut runtime = TestRuntime::new().unwrap();
        let lent = runtime.client();
        let slot: Slot = Default::default();
        let (stored, substitute) = (slot.clone(), lent.clone());
        let head = spawn_invocation(
            None,
            move |_, cmd_ctx, execution_client, _, _, _, on_event| {
                Box::pin(async move {
                    *execution_client = Rc::downgrade(&substitute);
                    let c = execution_client.upgrade();
                    assert!(c.is_some_and(|c| Rc::ptr_eq(&c, &substitute)));
                    let (waiter, fut) = TestWaiter::pair(cmd_ctx.client.clone());
                    *stored.borrow_mut() = Some(waiter);
                    on_event(
                        cmd_ctx,
                        execution_client,
                        crate::cmd::invocation::CommandEvent::Suspend,
                    );
                    if let Some(status) = fut.await {
                        if let Some(c) = execution_client.upgrade() {
                            if c.attached_session().upgrade().is_none() {
                                c.set_return_value(status);
                            }
                        }
                    }
                    ExecOutcome::ok()
                })
            },
        );
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        let waiter = slot.take().unwrap();
        assert!(waiter.client().is_none());
        waiter.finish(5);
        assert_eq!(lent.return_value(), 0);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(head.upgrade().is_none());
    }

    #[test]
    fn a_client_queue_item_records_its_client() {
        let mut runtime = TestRuntime::new().unwrap();
        let owner = runtime.client();
        let slot: Slot = Default::default();
        let head = waiting(Some(&owner), &slot);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        let waiter = slot.take().unwrap();
        assert!(waiter.client().is_some_and(|c| Rc::ptr_eq(&c, &owner)));
        waiter.resume();
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(head.upgrade().is_none());
    }

    #[test]
    fn a_deferred_item_from_a_lent_item_records_the_lent_client() {
        let mut runtime = TestRuntime::new().unwrap();
        let lent = runtime.client();
        let slot: Slot = Default::default();
        let (inserted, substitute) = (slot.clone(), lent.clone());
        let head = spawn_invocation(None, move |_, _, execution_client, _, _, _, _| {
            Box::pin(async move {
                *execution_client = Rc::downgrade(&substitute);
                ExecOutcome::tail(move |ctx| {
                    Box::pin(async move {
                        let cmd_val = dummy_cmd();
                        let _ = run_with_exec(
                            &cmd_val,
                            ctx,
                            move |_, child_ctx, child_client, _, _, _, child_event| {
                                Box::pin(async move {
                                    let (waiter, fut) = TestWaiter::pair(child_ctx.client.clone());
                                    *inserted.borrow_mut() = Some(waiter);
                                    child_event(
                                        child_ctx,
                                        child_client,
                                        crate::cmd::invocation::CommandEvent::Suspend,
                                    );
                                    if let Some(status) = fut.await {
                                        if let Some(cl) = child_client.upgrade() {
                                            if cl.attached_session().upgrade().is_none() {
                                                cl.set_return_value(status);
                                            }
                                        }
                                    }
                                    ExecOutcome::ok()
                                })
                            },
                        )
                        .await;
                    })
                })
            })
        });
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(head.upgrade().is_some());
        let waiter = slot.take().unwrap();
        assert!(waiter.client().is_some_and(|c| Rc::ptr_eq(&c, &lent)));
        waiter.finish(3);
        assert_eq!(lent.return_value(), 0);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert_eq!(lent.return_value(), 3);
        assert!(head.upgrade().is_none());
    }

    #[test]
    fn dropping_a_lent_client_keeps_the_deferred_future_alive() {
        let mut runtime = TestRuntime::new().unwrap();
        let lent = runtime.client();
        let slot: Slot = Default::default();
        let inserted = slot.clone();
        let substitute = Rc::downgrade(&lent);
        let head = spawn_invocation(None, move |_, _, execution_client, _, _, _, _| {
            Box::pin(async move {
                *execution_client = substitute;
                ExecOutcome::tail(move |ctx| {
                    Box::pin(async move {
                        let cmd_val = dummy_cmd();
                        let _ = run_with_exec(
                            &cmd_val,
                            ctx,
                            move |_, child_ctx, child_client, _, _, _, child_event| {
                                Box::pin(async move {
                                    assert!(tiri_core::reactor::running_server_command().is_some());
                                    let (waiter, future) =
                                        TestWaiter::pair(child_ctx.client.clone());
                                    *inserted.borrow_mut() = Some(waiter);
                                    child_event(
                                        child_ctx,
                                        child_client,
                                        crate::cmd::invocation::CommandEvent::Suspend,
                                    );
                                    let _ = future.await;
                                    ExecOutcome::ok()
                                })
                            },
                        )
                        .await;
                    })
                })
            })
        });
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        let waiter = slot.take().unwrap();
        assert!(waiter.client().is_some());
        let client = Rc::downgrade(&lent);
        runtime.disconnect(lent);
        assert!(client.upgrade().is_none());
        assert!(head.upgrade().is_some());
        assert!(!waiter.is_cancelled());
        waiter.resume();
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(head.upgrade().is_none());
    }

    #[test]
    fn finish_reports_the_status_only_to_a_client_sessionless_at_finish() {
        let mut runtime = TestRuntime::new().unwrap();
        let owner = runtime.client();
        use tiri_core::options::{OptionsScope, options_create};
        use tiri_core::shared::session::SessionRef;

        let session = SessionRef::create(
            None,
            Some(c"queue-test"),
            c"/",
            tiri_core::environ::environ_create(),
            Some(options_create(Some(OptionsScope::GlobalSession))),
            None,
        );
        let window = tiri_core::window::window_create(80, 24, 0, 0);
        session.attach_window(&window, 0).unwrap();
        assert_eq!(session.select_index(0), 0);
        owner.set_session(Some(&session));
        let (first, second): (Slot, Slot) = Default::default();
        let first_item = waiting(Some(&owner), &first);
        let second_item = waiting(Some(&owner), &second);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        owner.set_session(None);
        first.take().unwrap().finish(7);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert_eq!(owner.return_value(), 7);
        assert!(first_item.upgrade().is_none());
        owner.set_session(Some(&session));
        second.take().unwrap().finish(9);
        assert_eq!(owner.return_value(), 7);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(second_item.upgrade().is_none());
        owner.set_session(None);
        session.destroy(false, c"queue-test");
    }

    #[test]
    fn a_waiter_is_cancelled_once_its_item_drops() {
        let mut runtime = TestRuntime::new().unwrap();
        let owner = runtime.client();
        let slot: Slot = Default::default();
        let head = waiting(Some(&owner), &slot);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        let waiter = slot.take().unwrap();
        assert!(!waiter.is_cancelled());
        let client = Rc::downgrade(&owner);
        runtime.disconnect(owner);
        assert!(
            client.upgrade().is_none(),
            "a waiter does not retain its client"
        );
        assert!(head.upgrade().is_none());
        assert!(waiter.is_cancelled());
        assert!(waiter.client().is_none());
        waiter.resume();
    }
}
