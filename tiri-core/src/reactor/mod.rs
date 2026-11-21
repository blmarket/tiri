//! Application compatibility over tiri-rt and tiri-buffer.
//!
//! Streams own their buffers. Task handles own their cancellable futures;
//! callbacks run without registry borrows. Descriptor leases are
//! owned by each task and close after an executing poll finishes.
//! The client and server create their runtimes and move them into the process
//! loop. Scheduling helpers use the current handle without creating a runtime.
#![allow(clippy::missing_safety_doc)]
mod queue;
mod streams;
mod tasks;
mod timers;
pub use queue::{ServerCommand, enqueue, running_server_command};
pub(crate) use queue::{CommandQueue, drain_server_commands};
use std::os::fd::BorrowedFd;
pub(crate) use streams::StreamState;
pub use streams::{
    bufferevent_disable, bufferevent_enable, bufferevent_get_input, bufferevent_get_output,
    bufferevent_new, bufferevent_setwatermark, bufferevent_write, bufferevent_write_buffer,
    BufferEvent, Interests, StreamError, StreamHandle, StreamResult,
};
pub use tasks::{defer, task_start};
pub use timers::{background_timer, cancel_background_timers, Timer};

/// Create a task-owned registration; no raw descriptor lookup survives this call.
pub(crate) fn io(fd: BorrowedFd<'_>) -> std::io::Result<tiri_rt::Io> {
    let lease = fd.try_clone_to_owned()?;
    tiri_rt::Io::new(lease)
}
/// Free compatibility streams before dropping the runtime that drives them.
/// Taking ownership keeps shutdown outside an active runtime poll.
pub fn shutdown_runtime(runtime: tiri_rt::Runtime) {
    queue::clear();
    streams::clear();
    drop(runtime);
}
pub(crate) async fn yield_now() {
    let mut yielded = false;
    std::future::poll_fn(|cx| {
        if yielded {
            return std::task::Poll::Ready(());
        }
        yielded = true;
        cx.local_waker().wake_by_ref();
        std::task::Poll::Pending
    })
    .await
}

#[cfg(any(test, feature = "test-support"))]
pub struct TestRuntime(Option<tiri_rt::Runtime>);

#[cfg(any(test, feature = "test-support"))]
impl TestRuntime {
    pub fn new() -> std::io::Result<Self> {
        tiri_rt::Runtime::new().map(|runtime| Self(Some(runtime)))
    }
}

#[cfg(any(test, feature = "test-support"))]
impl std::ops::Deref for TestRuntime {
    type Target = tiri_rt::Runtime;

    fn deref(&self) -> &Self::Target {
        self.0.as_ref().unwrap()
    }
}

#[cfg(any(test, feature = "test-support"))]
impl std::ops::DerefMut for TestRuntime {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.0.as_mut().unwrap()
    }
}

#[cfg(any(test, feature = "test-support"))]
impl Drop for TestRuntime {
    fn drop(&mut self) {
        shutdown_runtime(self.0.take().unwrap());
    }
}
