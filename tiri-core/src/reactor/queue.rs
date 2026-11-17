use crate::server_client::Client as _;
use crate::shared::client::ClientRef;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{LocalWaker, Poll};

type Job = Pin<Box<dyn Future<Output = ()>>>;

#[derive(Default)]
struct Pending {
    jobs: VecDeque<Job>,
    wake: Option<LocalWaker>,
}

struct Runner {
    task: tiri_rt::Task,
    pending: Rc<RefCell<Pending>>,
}

#[derive(Default)]
pub(crate) struct CommandQueue {
    runner: Option<Runner>,
}

impl CommandQueue {
    pub(crate) fn push(&mut self, job: Job) {
        let runner = self.runner.get_or_insert_with(|| {
            let pending = Rc::new(RefCell::new(Pending::default()));
            let observer = Rc::downgrade(&pending);
            let task = tiri_rt::Handle::current()
                .spawn(async move {
                    loop {
                        let job = std::future::poll_fn(|cx| {
                            let Some(pending) = observer.upgrade() else {
                                return Poll::Ready(None);
                            };
                            let mut pending = pending.borrow_mut();
                            if let Some(job) = pending.jobs.pop_front() {
                                Poll::Ready(Some(job))
                            } else {
                                pending.wake = Some(cx.local_waker().clone());
                                Poll::Pending
                            }
                        })
                        .await;
                        let Some(job) = job else {
                            return;
                        };
                        job.await;
                        super::yield_now().await;
                    }
                })
                .expect("schedule command queue");
            Runner { task, pending }
        });
        let wake = {
            let mut pending = runner.pending.borrow_mut();
            pending.jobs.push_back(job);
            pending.wake.take()
        };
        if let Some(wake) = wake {
            wake.wake();
        }
    }
}

thread_local! {
    static SERVER_COMMANDS: RefCell<CommandQueue> = RefCell::default();
}

pub fn enqueue(client: Option<&ClientRef>, work: impl Future<Output = ()> + 'static) {
    if let Some(client) = client {
        client.enqueue(work);
    } else {
        SERVER_COMMANDS.with_borrow_mut(|queue| queue.push(Box::pin(work)));
    }
}

pub(super) fn clear() {
    let queue = SERVER_COMMANDS.with_borrow_mut(std::mem::take);
    drop(queue);
}
