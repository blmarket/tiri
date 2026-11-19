use std::future::Future;
use std::io;
use std::pin::Pin;
use std::rc::{Rc, Weak};
use std::task::{Context, Poll};
use std::time::Instant;

use super::runtime::{Core, Handle, invalid};

/// Cancellation-safe absolute monotonic deadline wait.
pub struct Sleep {
    core: Weak<Core>,
    deadline: Option<Instant>,
    key: Option<(Instant, usize)>,
}

impl Sleep {
    /// Wait for an absolute monotonic deadline on the current runtime.
    /// Dropping the wait cancels it.
    ///
    /// # Panics
    /// Panics if no runtime is initialized on this thread.
    #[track_caller]
    pub fn new(deadline: Instant) -> Self {
        Self {
            core: Rc::downgrade(&Handle::current().core),
            deadline: Some(deadline),
            key: None,
        }
    }

    /// On first poll, wait until the runtime next dispatches expired timers.
    #[track_caller]
    pub fn next_turn() -> Self {
        Self {
            core: Rc::downgrade(&Handle::current().core),
            deadline: None,
            key: None,
        }
    }
}

impl Future for Sleep {
    type Output = io::Result<()>;
    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let core = self.core.upgrade().ok_or_else(invalid)?;
        core.check()?;
        let elapsed = match self.deadline {
            Some(deadline) => Instant::now() >= deadline,
            None => self
                .key
                .is_some_and(|key| !core.timers.borrow().contains_key(&key)),
        };
        if elapsed {
            if let Some(key) = self.key.take() {
                core.timers.borrow_mut().remove(&key);
            }
            return Poll::Ready(Ok(()));
        }
        let key = match self.key {
            Some(key) => key,
            None => {
                let key = (self.deadline.unwrap_or_else(Instant::now), core.allocate()?);
                self.key = Some(key);
                key
            }
        };
        core.timers
            .borrow_mut()
            .insert(key, context.local_waker().clone());
        Poll::Pending
    }
}

impl Drop for Sleep {
    fn drop(&mut self) {
        if let (Some(core), Some(key)) = (self.core.upgrade(), self.key.take()) {
            core.timers.borrow_mut().remove(&key);
        }
    }
}
