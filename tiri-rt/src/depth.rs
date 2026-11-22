use std::future::Future;
use std::pin::Pin;
use std::task::{Context, ContextBuilder, Poll};

#[derive(Debug, Clone, Copy)]
struct PollDepth(u32);

/// Returned when a [`DepthCountedFuture`] exceeds its maximum poll nesting
/// depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DepthExceeded;

/// A `Future` combinator that bounds poll nesting depth via `Context::ext`.
pub struct DepthCountedFuture<F: Future> {
    inner: F,
    max_depth: u32,
}

impl<F: Future> DepthCountedFuture<F> {
    pub fn new(inner: F, max_depth: u32) -> Self {
        Self { inner, max_depth }
    }
}

impl<F: Future + Unpin> Future for DepthCountedFuture<F> {
    type Output = Result<F::Output, DepthExceeded>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let current = cx.ext().downcast_ref::<PollDepth>().map_or(0, |d| d.0);
        if current > self.max_depth {
            return Poll::Ready(Err(DepthExceeded));
        }
        let mut child_depth = PollDepth(current + 1);
        let mut child_cx = ContextBuilder::from(cx).ext(&mut child_depth).build();
        Pin::new(&mut self.inner).poll(&mut child_cx).map(Ok)
    }
}

#[cfg(test)]
mod tests {
    use super::{DepthCountedFuture, DepthExceeded, PollDepth};
    use std::cell::Cell;
    use std::future::Future;
    use std::pin::Pin;
    use std::rc::Rc;
    use std::task::{Context, ContextBuilder, LocalWake, LocalWaker, Poll, Waker};

    fn recurse(
        remaining: u32,
        max_depth: u32,
    ) -> DepthCountedFuture<Pin<Box<dyn Future<Output = Result<u32, DepthExceeded>>>>> {
        DepthCountedFuture::new(
            Box::pin(async move {
                if remaining == 0 {
                    Ok(0)
                } else {
                    Ok(1 + recurse(remaining - 1, max_depth).await??)
                }
            }),
            max_depth,
        )
    }

    fn poll_once<F: Future + Unpin>(mut future: F) -> F::Output {
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        match Pin::new(&mut future).poll(&mut cx) {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("test future unexpectedly pending"),
        }
    }

    #[test]
    fn bounds_nested_polls_without_global_state() {
        assert_eq!(poll_once(recurse(5, 5)), Ok(Ok(5)));
        assert_eq!(poll_once(recurse(6, 5)), Ok(Err(DepthExceeded)));
        assert_eq!(poll_once(recurse(2, 5)), Ok(Ok(2)));
    }

    #[test]
    fn preserves_local_waker_and_increments_child_depth() {
        struct CountWake(Cell<u32>);
        impl LocalWake for CountWake {
            fn wake(self: Rc<Self>) {
                self.0.set(self.0.get() + 1);
            }
            fn wake_by_ref(self: &Rc<Self>) {
                self.0.set(self.0.get() + 1);
            }
        }

        let wake = Rc::new(CountWake(Cell::new(0)));
        let local_waker = LocalWaker::from(wake.clone());
        let mut cx = ContextBuilder::from_waker(Waker::noop())
            .local_waker(&local_waker)
            .build();

        let mut fut = DepthCountedFuture::new(
            Box::pin(std::future::poll_fn(|cx| {
                cx.local_waker().wake_by_ref();
                Poll::Ready(cx.ext().downcast_ref::<PollDepth>().map(|d| d.0))
            })),
            5,
        );
        assert_eq!(Pin::new(&mut fut).poll(&mut cx), Poll::Ready(Ok(Some(1))));
        assert_eq!(wake.0.get(), 1);
    }
}
