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
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::{CStr, CString, OsStr};
use std::os::unix::ffi::OsStrExt;

struct ConfigState {
    client: ClientWeak,
    finished: bool,
    quiet: bool,
    causes: VecDeque<CString>,
    files: Vec<CString>,
}

impl ConfigState {
    const fn new() -> Self {
        Self {
            client: std::rc::Weak::new(),
            finished: false,
            quiet: true,
            causes: VecDeque::new(),
            files: Vec::new(),
        }
    }
}

thread_local! {
    static CFG: RefCell<ConfigState> = const { RefCell::new(ConfigState::new()) };
}

pub(crate) fn configure(files: Vec<CString>, report_missing: bool) {
    CFG.with_borrow_mut(|cfg| {
        cfg.files = files;
        cfg.quiet = !report_missing;
    });
}

pub fn with_cfg_files<R>(f: impl FnOnce(&[CString]) -> R) -> R {
    CFG.with_borrow(|cfg| f(&cfg.files))
}

pub fn cfg_finished() -> bool {
    CFG.with_borrow(|cfg| cfg.finished)
}

pub fn cfg_client() -> Option<ClientRef> {
    CFG.with_borrow(|cfg| cfg.client.upgrade())
}

pub fn cfg_forget_client(client: &ClientRef) {
    CFG.with_borrow_mut(|cfg| {
        if cfg.client.ptr_eq(&std::rc::Rc::downgrade(client)) {
            cfg.client = std::rc::Weak::new();
        }
    });
}

async fn cfg_client_wait(receiver: crate::tiri_rt::oneshot::Receiver<()>) {
    if !cfg_finished() && receiver.await.is_none() {
        std::future::pending::<()>().await;
    }
}

fn cfg_done(waiter: Option<crate::tiri_rt::oneshot::Sender<()>>) {
    if cfg_finished() {
        return;
    }
    CFG.with_borrow_mut(|cfg| cfg.finished = true);
    cfg_show_causes(None);
    if let Some(waiter) = waiter {
        let _ = waiter.send(());
    }
    prompt_load_history();
}

pub fn start_cfg() {
    let registry_c_owner = ClientRegistry::first();
    let (flags, files) = CFG.with_borrow_mut(|cfg| {
        cfg.client = registry_c_owner
            .as_ref()
            .map_or_else(std::rc::Weak::new, std::rc::Rc::downgrade);
        let flags = if cfg.quiet { PARSE_QUIET } else { 0 };
        (flags, cfg.files.clone())
    });
    let waiter = if let Some(owner) = registry_c_owner.as_ref() {
        let (done, receiver) = crate::tiri_rt::oneshot::channel();
        enqueue(Some(owner), cfg_client_wait(receiver));
        Some(done)
    } else {
        None
    };
    for path in &files {
        load_cfg(path, registry_c_owner.as_ref(), flags);
    }
    enqueue(None, async move {
        cfg_done(waiter);
    });
}

pub fn load_cfg(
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
    CFG.with_borrow_mut(|cfg| cfg.causes.push_back(msg));
}

fn cfg_drain_causes(mut deliver: impl FnMut(&CStr)) {
    loop {
        let cause = CFG.with_borrow_mut(|cfg| cfg.causes.pop_front());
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
    if CFG.with_borrow(|cfg| cfg.causes.is_empty()) {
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
    use super::{cfg_client_wait, cfg_done, cfg_finished, enqueue, ClientRef, CFG};
    use crate::options::{options_table, OptionsScope};
    use crate::server_client::queue_test_clients;
    use crate::server_client::Client as _;
    use crate::shared::client::CLIENT_DEAD;
    use crate::tiri_rt::oneshot;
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
            CFG.with_borrow_mut(|cfg| cfg.finished = false);
            Self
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
    ) -> (Weak<()>, oneshot::Sender<()>) {
        let guard = Rc::new(());
        let head = Rc::downgrade(&guard);
        let (done, receiver) = oneshot::channel();
        enqueue(Some(owner), async move {
            let _guard = guard;
            cfg_client_wait(receiver).await;
        });
        let (ran, capture) = (ran.clone(), SetOnDrop(released.clone()));
        enqueue(Some(owner), async move {
            let _capture = &capture;
            ran.set(true);
        });
        (head, done)
    }

    #[test]
    fn cfg_done_resumes_the_waiting_startup_client() {
        let mut runtime = crate::reactor::TestRuntime::new().unwrap();
        let _options = Options::new();
        let owner = queue_test_clients::with_queue();
        let (ran, released) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
        let (head, waiter) = startup_queue(&owner, &ran, &released);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(!waiter.is_closed());
        assert!(!ran.get());

        cfg_done(Some(waiter));
        assert!(cfg_finished());
        assert!(!ran.get());
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(head.upgrade().is_none());
        assert!(ran.get());
    }

    #[test]
    fn the_startup_client_does_not_wait_for_a_finished_config() {
        let mut runtime = crate::reactor::TestRuntime::new().unwrap();
        let _options = Options::new();
        CFG.with_borrow_mut(|cfg| cfg.finished = true);
        let owner = queue_test_clients::with_queue();
        let (ran, released) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
        let (_head, waiter) = startup_queue(&owner, &ran, &released);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(ran.get());
        assert!(waiter.is_closed());
    }

    #[test]
    fn a_freed_startup_client_is_not_retained_and_cfg_done_skips_it() {
        let mut runtime = crate::reactor::TestRuntime::new().unwrap();
        let _options = Options::new();
        let owner = queue_test_clients::with_queue();
        let (ran, released) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
        let (head, waiter) = startup_queue(&owner, &ran, &released);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        owner.update_flags(CLIENT_DEAD as u64, 0);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();

        let client = Rc::downgrade(&owner);
        drop(owner);
        assert!(client.upgrade().is_none());
        assert!(head.upgrade().is_none());
        assert!(released.get());
        assert!(waiter.is_closed());

        cfg_done(Some(waiter));
        assert!(!ran.get());
    }
}
