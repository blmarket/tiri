use super::*;
use crate::reactor::{enqueue, TestRuntime};
use crate::server_client::queue_test_clients as clients;
use crate::shared::client::CLIENT_DEAD;
use std::pin::Pin;
use std::rc::{Rc, Weak};
use std::time::Duration;

fn channel<R>(name: &CStr, f: impl FnOnce(&wait_channel) -> R) -> Option<R> {
    WAIT_CHANNELS.with_borrow(|channels| channels.entries.get(name).map(f))
}

fn with_channel_mut<R>(name: &CStr, f: impl FnOnce(&mut wait_channel) -> R) -> R {
    WAIT_CHANNELS.with_borrow_mut(|channels| f(wait_channel_add(channels, name)))
}

fn event_sinks() -> Vec<EventSinkId> {
    WAIT_EVENT_ITEMS.with_borrow(|state| state.items.iter().map(|wei| wei.sink.0).collect())
}

fn event_waiter_cancelled(index: usize) -> bool {
    WAIT_EVENT_ITEMS.with_borrow(|state| state.items[index].waiter.is_cancelled())
}

struct OnWake(std::cell::Cell<Option<Box<dyn FnOnce()>>>);
impl std::task::LocalWake for OnWake {
    fn wake(self: Rc<Self>) {
        if let Some(on_wake) = self.0.take() {
            on_wake();
        }
    }
}

fn waiter_on_wake(
    on_wake: impl FnOnce() + 'static,
) -> (Waiter, crate::tiri_rt::oneshot::Receiver<()>) {
    let (done, mut resumed) = tiri_rt::oneshot::channel();
    let waiter = Waiter {
        client: Weak::new(),
        done,
    };
    let waker = std::task::LocalWaker::from(Rc::new(OnWake(std::cell::Cell::new(Some(Box::new(
        on_wake,
    ))))));
    let mut context = std::task::ContextBuilder::from_waker(std::task::Waker::noop())
        .local_waker(&waker)
        .build();
    assert!(std::pin::Pin::new(&mut resumed)
        .poll(&mut context)
        .is_pending());
    (waiter, resumed)
}

fn recorded_waiters(
    count: usize,
    trace: &Rc<RefCell<Vec<usize>>>,
) -> (Vec<Waiter>, Vec<crate::tiri_rt::oneshot::Receiver<()>>) {
    (0..count)
        .map(|index| {
            let trace = trace.clone();
            waiter_on_wake(move || trace.borrow_mut().push(index))
        })
        .unzip()
}

type WaitOp = fn(&ClientRef, &CStr) -> Option<Pin<Box<dyn Future<Output = ()>>>>;

fn enqueue_wait(owner: &ClientRef, name: &'static CStr, op: WaitOp) -> Weak<()> {
    let guard = Rc::new(());
    let item = Rc::downgrade(&guard);
    let client = Rc::downgrade(owner);
    enqueue(Some(owner), async move {
        let _guard = guard;
        let owner = client.upgrade().unwrap();
        let wait = op(&owner, name);
        drop(owner);
        if let Some(wait) = wait {
            wait.await;
        }
    });
    item
}

fn run_on(
    runtime: &mut TestRuntime,
    owner: &ClientRef,
    name: &'static CStr,
    op: WaitOp,
) -> Weak<()> {
    let item = enqueue_wait(owner, name, op);
    runtime.poll(Some(Duration::ZERO)).unwrap();
    item
}

fn wait_fn(owner: &ClientRef, name: &CStr) -> Option<Pin<Box<dyn Future<Output = ()>>>> {
    wait_channel_wait(Some(owner), Rc::downgrade(owner), name)
        .unwrap()
        .map(|wait| Box::pin(wait) as _)
}

fn lock_fn(owner: &ClientRef, name: &CStr) -> Option<Pin<Box<dyn Future<Output = ()>>>> {
    wait_channel_lock(Some(owner), Rc::downgrade(owner), name)
        .unwrap()
        .map(|wait| Box::pin(wait) as _)
}

fn unlock_fn(_: &ClientRef, name: &CStr) -> Option<Pin<Box<dyn Future<Output = ()>>>> {
    wait_channel_unlock(name).unwrap();
    None
}

fn signal_fn(_: &ClientRef, name: &CStr) -> Option<Pin<Box<dyn Future<Output = ()>>>> {
    wait_channel_signal(name);
    None
}

#[test]
fn signal_resumes_waiters_in_fifo_order() {
    let (trace, locked) = Default::default();
    let (waiters, _resumed) = recorded_waiters(128, &trace);
    let (lockers, _locking) = recorded_waiters(4, &locked);
    with_channel_mut(c"fifo", |wc| {
        wc.waiters.extend(waiters);
        wc.lockers.extend(lockers);
    });
    wait_channel_signal(c"fifo");
    assert_eq!(*trace.borrow(), (0..128).collect::<Vec<_>>());
    assert_eq!(
        channel(c"fifo", |wc| (wc.waiters.len(), wc.woken)),
        Some((0, 0))
    );
    assert!(locked.borrow().is_empty());
    assert_eq!(channel(c"fifo", |wc| wc.lockers.len()), Some(4));
}

#[test]
fn unlock_hands_the_lock_to_the_first_locker_only() {
    let mut runtime = TestRuntime::new().unwrap();
    let [holder, first, second] = [(); 3].map(|_| clients::with_queue());
    assert!(run_on(&mut runtime, &holder, c"l", lock_fn)
        .upgrade()
        .is_none());
    let first_item = run_on(&mut runtime, &first, c"l", lock_fn);
    let second_item = run_on(&mut runtime, &second, c"l", lock_fn);
    assert!(first_item.upgrade().is_some() && second_item.upgrade().is_some());

    assert!(run_on(&mut runtime, &holder, c"l", unlock_fn)
        .upgrade()
        .is_none());
    runtime.poll(Some(Duration::ZERO)).unwrap();
    runtime.poll(Some(Duration::ZERO)).unwrap();
    assert!(first_item.upgrade().is_none());
    assert!(second_item.upgrade().is_some());
    assert_eq!(channel(c"l", |wc| wc.locked), Some(1));

    assert!(run_on(&mut runtime, &first, c"l", unlock_fn)
        .upgrade()
        .is_none());
    runtime.poll(Some(Duration::ZERO)).unwrap();
    assert!(second_item.upgrade().is_none());
    assert_eq!(channel(c"l", |wc| wc.locked), Some(1));

    assert!(run_on(&mut runtime, &second, c"l", unlock_fn)
        .upgrade()
        .is_none());
    assert_eq!(channel(c"l", |wc| wc.locked), Some(0));
}

fn reenter_on_wake(
    owner: &ClientRef,
    name: &'static CStr,
    exec: WaitOp,
) -> (
    Waiter,
    crate::tiri_rt::oneshot::Receiver<()>,
    Rc<std::cell::OnceCell<Weak<()>>>,
) {
    let reentered = Rc::new(std::cell::OnceCell::new());
    let (owner, cell) = (owner.clone(), reentered.clone());
    let (waiter, resumed) = waiter_on_wake(move || {
        let item = enqueue_wait(&owner, name, exec);
        assert!(cell.set(item).is_ok());
    });
    (waiter, resumed, reentered)
}

#[test]
fn a_waiter_woken_by_signal_can_wait_again_on_the_same_channel() {
    let mut runtime = TestRuntime::new().unwrap();
    let owner = clients::with_queue();
    let (waiter, _resumed, rewaited) = reenter_on_wake(&owner, c"rewait", wait_fn);
    with_channel_mut(c"rewait", |wc| wc.waiters.push(waiter));

    wait_channel_signal(c"rewait");
    runtime.poll(Some(Duration::ZERO)).unwrap();
    let item = rewaited.get().expect("signal woke the waiter");
    assert!(item.upgrade().is_some());
    assert_eq!(
        channel(c"rewait", |wc| (wc.waiters.len(), wc.woken)),
        Some((1, 0))
    );

    wait_channel_signal(c"rewait");
    runtime.poll(Some(Duration::ZERO)).unwrap();
    assert!(item.upgrade().is_none());
}

#[test]
fn a_waiter_woken_by_signal_can_signal_the_same_channel_again() {
    let trace = Default::default();
    let (resignaller, _resignalled) = waiter_on_wake(|| {
        wait_channel_signal(c"resignal");
    });
    let (waiters, _resumed) = recorded_waiters(1, &trace);
    with_channel_mut(c"resignal", |wc| {
        wc.waiters.push(resignaller);
        wc.waiters.extend(waiters);
    });

    wait_channel_signal(c"resignal");
    assert_eq!(*trace.borrow(), [0]);
    assert_eq!(
        channel(c"resignal", |wc| (wc.waiters.len(), wc.woken)),
        Some((0, 1))
    );
}

#[test]
fn unlock_hands_the_lock_to_a_locker_that_unlocks_on_wake() {
    let mut runtime = TestRuntime::new().unwrap();
    let [holder, relay] = [(); 2].map(|_| clients::with_queue());
    assert!(run_on(&mut runtime, &holder, c"relay", lock_fn)
        .upgrade()
        .is_none());
    let (unlocker, _unlocking, unlocked) = reenter_on_wake(&relay, c"relay", unlock_fn);
    let trace = Default::default();
    let (next, _locking) = recorded_waiters(1, &trace);
    with_channel_mut(c"relay", |wc| {
        wc.lockers.push(unlocker);
        wc.lockers.extend(next);
    });

    assert!(run_on(&mut runtime, &holder, c"relay", unlock_fn)
        .upgrade()
        .is_none());
    let item = unlocked.get().expect("unlock handed over the lock");
    assert!(item.upgrade().is_none());
    assert_eq!(*trace.borrow(), [0]);
    assert_eq!(
        channel(c"relay", |wc| (wc.locked, wc.lockers.len())),
        Some((1, 0))
    );
}

#[test]
fn unlock_hands_the_lock_to_a_locker_that_relocks_on_wake() {
    let mut runtime = TestRuntime::new().unwrap();
    let [holder, relocker] = [(); 2].map(|_| clients::with_queue());
    assert!(run_on(&mut runtime, &holder, c"relock", lock_fn)
        .upgrade()
        .is_none());
    let (locker, _locking, relocked) = reenter_on_wake(&relocker, c"relock", lock_fn);
    with_channel_mut(c"relock", |wc| wc.lockers.push(locker));

    assert!(run_on(&mut runtime, &holder, c"relock", unlock_fn)
        .upgrade()
        .is_none());
    let item = relocked.get().expect("unlock handed over the lock");
    assert!(item.upgrade().is_some());
    assert_eq!(
        channel(c"relock", |wc| (wc.locked, wc.lockers.len())),
        Some((1, 1))
    );

    assert!(run_on(&mut runtime, &holder, c"relock", unlock_fn)
        .upgrade()
        .is_none());
    runtime.poll(Some(Duration::ZERO)).unwrap();
    assert!(item.upgrade().is_none());
    assert_eq!(
        channel(c"relock", |wc| (wc.locked, wc.lockers.len())),
        Some((1, 0))
    );
}

#[test]
fn flush_survives_a_locker_that_relocks_on_wake() {
    let mut runtime = TestRuntime::new().unwrap();
    let relocker = clients::with_queue();
    let (locker, _locking, relocked) = reenter_on_wake(&relocker, c"flushed", lock_fn);
    with_channel_mut(c"flushed", |wc| {
        wc.locked = 1;
        wc.lockers.push(locker);
    });

    wait_for_flush();
    runtime.poll(Some(Duration::ZERO)).unwrap();
    let item = relocked.get().expect("flush woke the locker");
    assert!(item.upgrade().is_none());
    assert_eq!(
        channel(c"flushed", |wc| (wc.locked, wc.woken, wc.lockers.len())),
        Some((1, 0, 0))
    );
}

#[test]
fn signal_skips_a_cancelled_waiter_and_stays_sticky() {
    let mut runtime = TestRuntime::new().unwrap();
    let gone = clients::with_queue();
    let gone_item = run_on(&mut runtime, &gone, c"c", wait_fn);
    drop(gone);
    assert!(gone_item.upgrade().is_none());
    assert_eq!(channel(c"c", |wc| wc.waiters[0].is_cancelled()), Some(true));

    let other = clients::with_queue();
    assert!(run_on(&mut runtime, &other, c"c", signal_fn)
        .upgrade()
        .is_none());
    assert_eq!(channel(c"c", |wc| wc.waiters.len()), Some(0));
    assert_eq!(channel(c"c", |wc| wc.woken), Some(1));
    assert!(run_on(&mut runtime, &other, c"c", wait_fn)
        .upgrade()
        .is_none());
    assert!(channel(c"c", |_| ()).is_none());
}

#[test]
fn client_lost_resumes_only_the_lost_clients_waiters() {
    let mut runtime = TestRuntime::new().unwrap();
    let [lost, kept, holder] = [(); 3].map(|_| clients::with_queue());
    let lost_waiter = run_on(&mut runtime, &lost, c"c", wait_fn);
    let kept_waiter = run_on(&mut runtime, &kept, c"c", wait_fn);
    assert!(run_on(&mut runtime, &holder, c"l", lock_fn)
        .upgrade()
        .is_none());

    wait_for_client_lost(&lost);
    runtime.poll(Some(Duration::ZERO)).unwrap();
    assert!(lost_waiter.upgrade().is_none());
    assert!(kept_waiter.upgrade().is_some());
    assert_eq!(channel(c"c", |wc| wc.waiters.len()), Some(1));

    let lost_locker = run_on(&mut runtime, &lost, c"l", lock_fn);
    let kept_locker = run_on(&mut runtime, &holder, c"l", lock_fn);
    wait_for_client_lost(&lost);
    runtime.poll(Some(Duration::ZERO)).unwrap();
    assert!(lost_locker.upgrade().is_none());
    assert!(kept_locker.upgrade().is_some());
    assert!(kept_waiter.upgrade().is_some());
    assert_eq!(channel(c"l", |wc| wc.lockers.len()), Some(1));
    assert_eq!(channel(c"l", |wc| wc.locked), Some(1));
}

#[test]
fn a_lost_client_waiting_in_wait_for_is_freed() {
    let mut runtime = TestRuntime::new().unwrap();
    let owner = clients::with_queue();
    let head = run_on(&mut runtime, &owner, c"c", wait_fn);
    owner.update_flags(CLIENT_DEAD as u64, 0);
    wait_for_client_lost(&owner);
    runtime.poll(Some(Duration::ZERO)).unwrap();
    assert!(head.upgrade().is_none());
    assert!(channel(c"c", |_| ()).is_none());
    let client = Rc::downgrade(&owner);
    drop(owner);
    assert!(client.upgrade().is_none());
}

fn wait_event(
    runtime: &mut TestRuntime,
    owner: &ClientRef,
    name: &CStr,
    filter: Option<&CStr>,
) -> Weak<()> {
    let guard = Rc::new(());
    let item = Rc::downgrade(&guard);
    let client = Rc::downgrade(owner);
    let format = filter
        .map(|_| CommandFormat::new(client.clone(), Some(c"wait-for"), Default::default(), None));
    let wait = wait_event_wait(Some(owner), client, format, name, filter, 0).unwrap();
    enqueue(Some(owner), async move {
        let _guard = guard;
        wait.await;
    });
    runtime.poll(Some(Duration::ZERO)).unwrap();
    item
}

fn fire(name: &CStr, value: &str) {
    let mut ep = crate::events_payload::event_payload_create();
    crate::events_payload::event_payload_set_string(&mut ep, c"value", |out| {
        out.write_all(value.as_bytes())
    });
    crate::events::events_fire(name, ep);
}

fn append_flag(owner: &ClientRef) -> Rc<std::cell::Cell<bool>> {
    let ran = Rc::new(std::cell::Cell::new(false));
    let flag = ran.clone();
    enqueue(Some(owner), async move {
        flag.set(true);
    });
    ran
}

#[test]
fn an_accepted_event_resumes_the_event_waiter() {
    let mut runtime = TestRuntime::new().unwrap();
    let owner = clients::with_queue();
    let head = wait_event(
        &mut runtime,
        &owner,
        c"@accepted",
        Some(c"#{==:#{value},y}"),
    );
    let ran = append_flag(&owner);
    let [sink] = event_sinks()[..] else {
        panic!("one event waiter")
    };
    assert!(head.upgrade().is_some());

    fire(c"@accepted", "y");
    assert!(event_sinks().is_empty());
    assert!(!crate::events::events_has_sink(sink));
    runtime.poll(Some(Duration::ZERO)).unwrap();
    assert!(head.upgrade().is_none());
    assert!(ran.get());
}

#[test]
fn a_rejected_event_keeps_the_event_waiter_suspended() {
    let mut runtime = TestRuntime::new().unwrap();
    let owner = clients::with_queue();
    let head = wait_event(
        &mut runtime,
        &owner,
        c"@rejected",
        Some(c"#{==:#{value},y}"),
    );
    let ran = append_flag(&owner);
    let [sink] = event_sinks()[..] else {
        panic!("one event waiter")
    };

    fire(c"@rejected", "x");
    runtime.poll(Some(Duration::ZERO)).unwrap();
    assert!(head.upgrade().is_some());
    assert!(!ran.get());
    assert_eq!(event_sinks(), [sink]);
    assert!(crate::events::events_has_sink(sink));

    fire(c"@rejected", "y");
    runtime.poll(Some(Duration::ZERO)).unwrap();
    assert!(head.upgrade().is_none());
    assert!(ran.get());
    assert!(!crate::events::events_has_sink(sink));
}

#[test]
fn a_dropped_event_waiter_is_pruned_by_the_next_event() {
    let mut runtime = TestRuntime::new().unwrap();
    let owner = clients::with_queue();
    let head = wait_event(&mut runtime, &owner, c"@dropped", None);
    let [sink] = event_sinks()[..] else {
        panic!("one event waiter")
    };
    drop(owner);
    assert!(head.upgrade().is_none());
    assert!(event_waiter_cancelled(0));

    fire(c"@dropped", "");
    assert!(event_sinks().is_empty());
    assert!(!crate::events::events_has_sink(sink));
}

#[test]
fn wake_resumes_the_first_matching_event_waiter_only() {
    let mut runtime = TestRuntime::new().unwrap();
    let [first, second] = [(); 2].map(|_| clients::with_queue());
    let first_item = wait_event(&mut runtime, &first, c"@wake", None);
    let second_item = wait_event(&mut runtime, &second, c"@wake", None);
    let [first_sink, second_sink] = event_sinks()[..] else {
        panic!("two event waiters")
    };
    wait_event_wake(c"@wake", c"").unwrap();
    runtime.poll(Some(Duration::ZERO)).unwrap();
    runtime.poll(Some(Duration::ZERO)).unwrap();
    assert!(first_item.upgrade().is_none());
    assert!(second_item.upgrade().is_some());
    assert!(!crate::events::events_has_sink(first_sink));
    assert_eq!(event_sinks(), [second_sink]);
}

#[test]
fn client_lost_resumes_only_the_lost_clients_event_waiters() {
    let mut runtime = TestRuntime::new().unwrap();
    let [lost, kept] = [(); 2].map(|_| clients::with_queue());
    let lost_item = wait_event(&mut runtime, &lost, c"@lost", None);
    let kept_item = wait_event(&mut runtime, &kept, c"@lost", None);
    let [lost_sink, kept_sink] = event_sinks()[..] else {
        panic!("two event waiters")
    };

    wait_for_client_lost(&lost);
    runtime.poll(Some(Duration::ZERO)).unwrap();
    runtime.poll(Some(Duration::ZERO)).unwrap();
    assert!(lost_item.upgrade().is_none());
    assert!(kept_item.upgrade().is_some());
    assert!(!crate::events::events_has_sink(lost_sink));
    assert_eq!(event_sinks(), [kept_sink]);
}

#[test]
fn flush_resumes_every_event_waiter() {
    let mut runtime = TestRuntime::new().unwrap();
    let [first, second] = [(); 2].map(|_| clients::with_queue());
    let items = [
        wait_event(&mut runtime, &first, c"@flush", None),
        wait_event(&mut runtime, &second, c"@flush", Some(c"0")),
    ];
    let sinks = event_sinks();
    assert_eq!(sinks.len(), 2);

    wait_for_flush();
    assert!(event_sinks().is_empty());
    for sink in sinks {
        assert!(!crate::events::events_has_sink(sink));
    }
    runtime.poll(Some(Duration::ZERO)).unwrap();
    runtime.poll(Some(Duration::ZERO)).unwrap();
    assert!(items.iter().all(|item| item.upgrade().is_none()));
}

#[test]
fn a_lost_client_waiting_for_an_event_is_freed() {
    let mut runtime = TestRuntime::new().unwrap();
    let owner = clients::with_queue();
    let head = wait_event(&mut runtime, &owner, c"@freed", None);
    let [sink] = event_sinks()[..] else {
        panic!("one event waiter")
    };
    owner.update_flags(CLIENT_DEAD as u64, 0);
    wait_for_client_lost(&owner);
    runtime.poll(Some(Duration::ZERO)).unwrap();
    assert!(head.upgrade().is_none());
    assert!(event_sinks().is_empty());
    assert!(!crate::events::events_has_sink(sink));
    let client = Rc::downgrade(&owner);
    drop(owner);
    assert!(client.upgrade().is_none());
}
