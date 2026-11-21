use crate::hooks::HookCommandContext;
use crate::server_client::Client as _;
use crate::shared::client::ClientRef;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::rc::{Rc, Weak};
use std::task::{ContextBuilder, LocalWake, LocalWaker, Poll, Waker};

type Job = Pin<Box<dyn Future<Output = ()>>>;

struct QueueWake(Weak<QueueState>);

impl LocalWake for QueueWake {
    fn wake(self: Rc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Rc<Self>) {
        if let Some(state) = self.0.upgrade() {
            state.wake();
        }
    }
}

struct QueueState {
    jobs: RefCell<VecDeque<Job>>,
    active: RefCell<Option<Job>>,
    ready: Cell<bool>,
    polling: Cell<bool>,
    cancelled: Cell<bool>,
    task_wake: RefCell<Option<LocalWaker>>,
    waker: LocalWaker,
}

impl QueueState {
    fn new() -> Rc<Self> {
        Rc::new_cyclic(|weak| Self {
            jobs: RefCell::default(),
            active: RefCell::new(None),
            ready: Cell::new(false),
            polling: Cell::new(false),
            cancelled: Cell::new(false),
            task_wake: RefCell::new(None),
            waker: LocalWaker::from(Rc::new(QueueWake(weak.clone()))),
        })
    }

    fn wake(&self) {
        if self.cancelled.get() {
            return;
        }
        self.ready.set(true);
        let wake = self.task_wake.borrow().clone();
        if let Some(wake) = wake {
            wake.wake();
        }
    }

    fn cancel(&self) {
        self.cancelled.set(true);
        self.ready.set(false);
        let active = self.active.borrow_mut().take();
        let jobs = std::mem::take(&mut *self.jobs.borrow_mut());
        let wake = self.task_wake.borrow_mut().take();
        drop(active);
        drop(jobs);
        drop(wake);
    }

    fn poll_one(&self) -> bool {
        if self.cancelled.get() || self.polling.get() || !self.ready.get() {
            return false;
        }
        let job = self
            .active
            .borrow_mut()
            .take()
            .or_else(|| self.jobs.borrow_mut().pop_front());
        let Some(mut current) = job else {
            self.ready.set(false);
            return false;
        };
        self.ready.set(false);
        self.polling.set(true);
        let mut cx = ContextBuilder::from_waker(Waker::noop())
            .local_waker(&self.waker)
            .build();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            current.as_mut().poll(&mut cx)
        }));
        self.polling.set(false);
        match result {
            Ok(Poll::Ready(())) => {
                drop(current);
                if !self.cancelled.get() && !self.jobs.borrow().is_empty() {
                    self.ready.set(true);
                }
            }
            Ok(Poll::Pending) => {
                if self.cancelled.get() {
                    drop(current);
                } else {
                    *self.active.borrow_mut() = Some(current);
                }
            }
            Err(panic) => {
                self.cancel();
                drop(current);
                std::panic::resume_unwind(panic);
            }
        }
        true
    }

    fn drain(&self) -> bool {
        let mut ran = false;
        while self.poll_one() {
            ran = true;
        }
        ran
    }
}

pub(crate) struct QueueHandle(Rc<QueueState>);

impl QueueHandle {
    pub(crate) fn drain(&self) -> bool {
        self.0.drain()
    }
}

struct Runner {
    _task: tiri_rt::Task,
    state: Rc<QueueState>,
}

impl Drop for Runner {
    fn drop(&mut self) {
        self.state.cancel();
    }
}

#[derive(Default)]
pub(crate) struct CommandQueue {
    runner: Option<Runner>,
}

impl CommandQueue {
    pub(crate) fn is_ready(&self) -> bool {
        self.runner
            .as_ref()
            .is_some_and(|runner| runner.state.ready.get())
    }

    pub(crate) fn handle(&self) -> Option<QueueHandle> {
        self.runner
            .as_ref()
            .map(|runner| QueueHandle(Rc::clone(&runner.state)))
    }

    pub(crate) fn push(&mut self, job: Job) {
        let runner = self.runner.get_or_insert_with(|| {
            let state = QueueState::new();
            let observer = Rc::downgrade(&state);
            let _task = tiri_rt::Handle::current()
                .spawn(std::future::poll_fn(move |cx| {
                    let Some(state) = observer.upgrade() else {
                        return Poll::Ready(());
                    };
                    *state.task_wake.borrow_mut() = Some(cx.local_waker().clone());
                    if state.poll_one() && state.ready.get() {
                        cx.local_waker().wake_by_ref();
                    }
                    Poll::Pending
                }))
                .expect("schedule command queue");
            Runner { _task, state }
        });
        runner.state.jobs.borrow_mut().push_back(job);
        if !runner.state.polling.get() && runner.state.active.borrow().is_none() {
            runner.state.wake();
        }
    }
}

pub struct ServerCommand {
    context: HookCommandContext,
    suspended: bool,
}

impl ServerCommand {
    pub fn hook_context(&self) -> &HookCommandContext {
        &self.context
    }

    pub fn track(context: HookCommandContext, suspended: bool) -> Rc<Self> {
        let command = Rc::new(Self { context, suspended });
        SERVER_COMMANDS.with_borrow_mut(|server| server.current = Rc::downgrade(&command));
        command
    }
}

#[derive(Default)]
struct ServerCommands {
    queue: CommandQueue,
    current: Weak<ServerCommand>,
}

thread_local! {
    static SERVER_COMMANDS: RefCell<ServerCommands> = RefCell::default();
}

pub fn enqueue(client: Option<&ClientRef>, work: impl Future<Output = ()> + 'static) {
    if let Some(client) = client {
        client.enqueue(work);
    } else {
        SERVER_COMMANDS.with_borrow_mut(|server| server.queue.push(Box::pin(work)));
    }
}

pub fn running_server_command() -> Option<Rc<ServerCommand>> {
    SERVER_COMMANDS.with_borrow(|server| {
        let command = server.current.upgrade()?;
        if command.suspended && !server.queue.is_ready() {
            return None;
        }
        Some(command)
    })
}

pub(crate) fn drain_server_commands() -> bool {
    let handle = SERVER_COMMANDS.with_borrow(|server| server.queue.handle());
    handle.is_some_and(|handle| handle.drain())
}

pub(super) fn clear() {
    let queue = SERVER_COMMANDS.with_borrow_mut(std::mem::take);
    drop(queue);
}

#[cfg(test)]
mod tests {
    use super::{CommandQueue, drain_server_commands, enqueue};
    use crate::reactor::TestRuntime;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::time::Duration;

    #[test]
    fn drain_completes_more_than_128_ready_jobs_without_polling_parked_work() {
        let mut runtime = TestRuntime::new().unwrap();
        let ran = Rc::new(Cell::new(0usize));
        for _ in 0..160 {
            let ran = ran.clone();
            enqueue(None, async move {
                ran.set(ran.get() + 1);
            });
        }
        let (tx, rx) = tiri_rt::oneshot::channel::<()>();
        let tail = Rc::new(Cell::new(false));
        let tail_flag = tail.clone();
        enqueue(None, async move {
            assert_eq!(rx.await, Some(()));
        });
        enqueue(None, async move {
            tail_flag.set(true);
        });

        assert!(drain_server_commands());
        assert_eq!(ran.get(), 160);
        assert!(!tail.get());
        assert!(!drain_server_commands());

        tx.send(()).unwrap();
        assert!(drain_server_commands());
        assert!(tail.get());
        assert!(!drain_server_commands());

        runtime.poll(Some(Duration::ZERO)).unwrap();
    }

    #[test]
    fn queue_can_be_dropped_mid_drain() {
        let mut runtime = TestRuntime::new().unwrap();
        let queue = Rc::new(RefCell::new(CommandQueue::default()));
        let owner = queue.clone();
        let finished = Rc::new(Cell::new(false));
        let finished_flag = finished.clone();
        queue.borrow_mut().push(Box::pin(async move {
            *owner.borrow_mut() = CommandQueue::default();
            finished_flag.set(true);
        }));
        let skipped = Rc::new(Cell::new(false));
        let skipped_flag = skipped.clone();
        queue.borrow_mut().push(Box::pin(async move {
            skipped_flag.set(true);
        }));

        let handle = queue.borrow().handle().expect("queue handle");
        assert!(handle.drain());
        assert!(finished.get());
        assert!(!skipped.get());
        runtime.poll(Some(Duration::ZERO)).unwrap();
    }
}
