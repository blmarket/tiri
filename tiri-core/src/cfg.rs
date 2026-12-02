use crate::actions::sources::compile_file;
use crate::actions::{Context, PARSE_ONLY, PARSE_QUIET};
use crate::control::control_notify_write;
use crate::format::bytes::{format_message_with, write_cstr};
use crate::log::{log_cstr, log_debug};
use crate::prompt_history::prompt_load_history;
use crate::reactor::enqueue;
use crate::server_client::Client as _;
use crate::server_client::ClientRegistry;
use crate::session::sessions;
use crate::session::Session as _;
use crate::shared::abi::uint64_t;
use crate::shared::client::{ClientRef, ClientWeak, CLIENT_CONTROL};
use crate::shared::errno::ErrorText;
use crate::shared::session::SessionRef;
use crate::window::Window as _;
use crate::window_copy::{window_copy_add, window_view_mode};
use crate::window_pane::WindowPane as _;
use crate::winlink::winlink_window;
use std::collections::VecDeque;
use std::ffi::{CStr, CString, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::sync::{Mutex, OnceLock};

thread_local! {
    static CFG_CLIENT: std::cell::Cell<ClientWeak> = const { std::cell::Cell::new(std::rc::Weak::new()) };
    static CFG_FINISHED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static CFG_QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
    static CFG_WAITER: std::cell::RefCell<Option<tiri_rt::oneshot::Sender<()>>> =
        const { std::cell::RefCell::new(None) };
}
static CFG_CAUSES: Mutex<VecDeque<CString>> = Mutex::new(VecDeque::new());
static CFG_FILES: OnceLock<Vec<CString>> = OnceLock::new();

pub fn cfg_set_files(files: Vec<CString>) {
    assert!(
        CFG_FILES.set(files).is_ok(),
        "configuration paths initialized twice"
    );
}

pub(crate) fn cfg_files() -> &'static [CString] {
    CFG_FILES.get().map_or(&[], Vec::as_slice)
}

pub fn cfg_report_missing() {
    CFG_QUIET.set(false);
}

pub fn cfg_finished() -> bool {
    CFG_FINISHED.get()
}

pub(crate) fn cfg_client() -> Option<ClientRef> {
    let observer = CFG_CLIENT.take();
    let client = observer.upgrade();
    CFG_CLIENT.set(observer);
    client
}

pub(crate) fn cfg_forget_client(client: &ClientRef) {
    let observer = CFG_CLIENT.take();
    if !observer.ptr_eq(&std::rc::Rc::downgrade(client)) {
        CFG_CLIENT.set(observer);
    }
}

async fn cfg_client_wait() {
    if !cfg_finished() {
        let (done, receiver) = tiri_rt::oneshot::channel();
        drop(CFG_WAITER.replace(Some(done)));
        if receiver.await.is_none() {
            std::future::pending::<()>().await;
        }
    }
}

fn cfg_done() {
    if cfg_finished() {
        return;
    }
    CFG_FINISHED.set(true);
    cfg_show_causes(None);
    let waiter = CFG_WAITER.take();
    if let Some(waiter) = waiter {
        let _ = waiter.send(());
    }
    prompt_load_history();
}

pub(crate) fn start_cfg() {
    let registry_c_owner = ClientRegistry::first();
    CFG_CLIENT.set(
        registry_c_owner
            .as_ref()
            .map_or_else(std::rc::Weak::new, std::rc::Rc::downgrade),
    );
    if let Some(owner) = registry_c_owner.as_ref() {
        enqueue(Some(owner), cfg_client_wait());
    }
    let flags = if CFG_QUIET.get() { PARSE_QUIET } else { 0 };
    for path in cfg_files() {
        load_cfg(path, registry_c_owner.as_ref(), flags);
    }
    enqueue(None, async {
        cfg_done();
    });
}

pub(crate) fn load_cfg(
    path: &CStr,
    c: Option<&ClientRef>,
    flags: ::core::ffi::c_int,
) -> ::core::ffi::c_int {
    log_debug(format_args!("loading {}", log_cstr(path)));
    let mut bytes = Vec::new();
    match std::fs::File::open(OsStr::from_bytes(path.to_bytes())) {
        Ok(mut file) => {
            let _ = std::io::Read::read_to_end(&mut file, &mut bytes);
        }
        Err(error) => {
            if error.kind() == std::io::ErrorKind::NotFound && flags & PARSE_QUIET != 0 {
                return 0;
            }
            cfg_add_cause(|out| {
                write_cstr(out, Some(&*path))?;
                out.write_all(b": ")?;
                write!(out, "{}", ErrorText(&error))
            });
            return -1;
        }
    }
    let commands = match compile_file(&bytes, path, c, flags) {
        Ok(commands) => commands,
        Err(error) => {
            cfg_add_cause(|out| write_cstr(out, error.as_c_str()));
            return -1;
        }
    };
    if flags & PARSE_ONLY != 0 {
        drop(commands);
        return 0;
    }
    let mut context = Context::new(std::rc::Weak::new(), None, None, 0);
    context.add_format(c"current_file", path);
    enqueue(None, async move {
        let _ = crate::actions::run(commands, context).await;
    });
    0
}

pub fn cfg_add_cause(write: impl FnOnce(&mut dyn std::io::Write) -> std::io::Result<()>) {
    let msg = format_message_with(write);
    CFG_CAUSES.lock().unwrap().push_back(msg);
}

fn cfg_drain_causes(mut deliver: impl FnMut(&CStr)) {
    loop {
        let cause = CFG_CAUSES.lock().unwrap().pop_front();
        let Some(cause) = cause else { break };
        deliver(&cause);
    }
}

pub fn cfg_print_causes(c: Option<&ClientRef>) {
    cfg_drain_causes(|cause| {
        if let Some(client) = c.filter(|client| client.flags() & CLIENT_CONTROL as uint64_t != 0) {
            control_notify_write(client, |out| {
                out.write_all(b"%config-error ")?;
                write_cstr(out, &*cause)
            });
        } else {
            ClientRef::print_line(c, |out| write_cstr(out, &*cause));
        }
    });
}

pub fn cfg_show_causes(s_owner: Option<&SessionRef>) {
    let mut s = s_owner.cloned();
    let c = ClientRegistry::first();
    if CFG_CAUSES.lock().unwrap().is_empty() {
        return;
    }
    if let Some(client) = c
        .as_ref()
        .filter(|client| client.flags() & CLIENT_CONTROL as uint64_t != 0)
    {
        cfg_drain_causes(|cause| {
            control_notify_write(client, |out| {
                out.write_all(b"%config-error ")?;
                write_cstr(out, &*cause)
            });
        });
    } else {
        if s.is_none() {
            s = c
                .as_ref()
                .and_then(|c| c.attached_session().upgrade())
                .or_else(sessions::first);
        }
        let Some(session) = s.filter(|session| session.is_attached()) else {
            return;
        };
        let pane_owner = winlink_window(&session.current_winlink())
            .expect("live window")
            .active_pane()
            .upgrade()
            .expect("view-mode pane");
        if !pane_owner.is_mode(&window_view_mode) {
            pane_owner.set_mode(None, &window_view_mode, None, None);
        }
        cfg_drain_causes(|cause| {
            window_copy_add(&pane_owner, 0, |out| write_cstr(out, &*cause));
        });
    }
}

#[cfg(test)]
mod cfg_wait_tests {
    use super::{
        cfg_client_wait, cfg_done, cfg_finished, enqueue, ClientRef, CFG_FINISHED, CFG_WAITER,
    };
    use crate::options::{options_table, OptionsScope};
    use crate::server_client::queue_test_clients;
    use crate::server_client::Client as _;
    use crate::shared::client::CLIENT_DEAD;
    use std::cell::Cell;
    use std::rc::{Rc, Weak};

    struct Options;
    impl Options {
        fn new() -> Self {
            let entry = options_table
                .iter()
                .find(|entry| entry.name == Some(c"history-file"))
                .unwrap();
            OptionsScope::GlobalServer.reset_default(entry);
            CFG_FINISHED.set(false);
            Self
        }
    }
    impl Drop for Options {
        fn drop(&mut self) {
            drop(CFG_WAITER.take());
        }
    }

    struct SetOnDrop(Rc<Cell<bool>>);
    impl Drop for SetOnDrop {
        fn drop(&mut self) {
            self.0.set(true);
        }
    }

    fn startup_queue(
        owner: &ClientRef,
        ran: &Rc<Cell<bool>>,
        released: &Rc<Cell<bool>>,
    ) -> Weak<()> {
        let guard = Rc::new(());
        let head = Rc::downgrade(&guard);
        enqueue(Some(owner), async move {
            let _guard = guard;
            cfg_client_wait().await;
        });
        let (ran, capture) = (ran.clone(), SetOnDrop(released.clone()));
        enqueue(Some(owner), async move {
            let _capture = &capture;
            ran.set(true);
        });
        head
    }

    #[test]
    fn cfg_done_resumes_the_waiting_startup_client() {
        let mut runtime = crate::reactor::TestRuntime::new().unwrap();
        let _options = Options::new();
        let owner = queue_test_clients::with_queue();
        let (ran, released) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
        let head = startup_queue(&owner, &ran, &released);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(CFG_WAITER.with_borrow(|waiter| waiter.as_ref().is_some_and(|w| !w.is_closed())));
        assert!(!ran.get());

        cfg_done();
        assert!(cfg_finished());
        assert!(CFG_WAITER.with_borrow(Option::is_none));
        assert!(!ran.get());
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(head.upgrade().is_none());
        assert!(ran.get());
    }

    #[test]
    fn the_startup_client_does_not_wait_for_a_finished_config() {
        let mut runtime = crate::reactor::TestRuntime::new().unwrap();
        let _options = Options::new();
        CFG_FINISHED.set(true);
        let owner = queue_test_clients::with_queue();
        let (ran, released) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
        startup_queue(&owner, &ran, &released);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(ran.get());
        assert!(CFG_WAITER.with_borrow(Option::is_none));
    }

    #[test]
    fn a_freed_startup_client_is_not_retained_and_cfg_done_skips_it() {
        let mut runtime = crate::reactor::TestRuntime::new().unwrap();
        let _options = Options::new();
        let owner = queue_test_clients::with_queue();
        let (ran, released) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
        let head = startup_queue(&owner, &ran, &released);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        owner.update_flags(CLIENT_DEAD as u64, 0);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();

        let client = Rc::downgrade(&owner);
        drop(owner);
        assert!(client.upgrade().is_none());
        assert!(head.upgrade().is_none());
        assert!(released.get());
        assert!(CFG_WAITER.with_borrow(|waiter| waiter.as_ref().is_some_and(|w| w.is_closed())));

        cfg_done();
        assert!(CFG_WAITER.with_borrow(Option::is_none));
        assert!(!ran.get());
    }
}
