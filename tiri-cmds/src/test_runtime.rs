use std::cell::RefCell;
use std::io;
use std::ops::{Deref, DerefMut};
use std::os::unix::net::UnixStream;
use std::time::Duration;
use tiri_core::options::{options_table, OptionsScope};
use tiri_core::options::{OPTIONS_TABLE_SERVER, OPTIONS_TABLE_SESSION, OPTIONS_TABLE_WINDOW};
use tiri_core::r#proc::proc_start;
use tiri_core::reactor::shutdown_runtime;
use tiri_core::refbox::RefBox;
use tiri_core::server_client::{Client, ClientRegistry};
use tiri_core::shared::client::ClientRef;
use tiri_core::shared::process::tmuxproc;
use tiri_core::tiri_rt::Runtime;
use tiri_core::tmux::set_socket_path;

pub(crate) struct TestRuntime {
    runtime: Option<Runtime>,
    process: RefBox<tmuxproc>,
    sockets: RefCell<Vec<UnixStream>>,
}

impl TestRuntime {
    pub(crate) fn new() -> io::Result<Self> {
        tiri_core::actions::install(&crate::ENGINE);
        for entry in options_table
            .iter()
            .take_while(|entry| entry.name.is_some())
        {
            for (flag, scope) in [
                (OPTIONS_TABLE_SERVER, OptionsScope::GlobalServer),
                (OPTIONS_TABLE_SESSION, OptionsScope::GlobalSession),
                (OPTIONS_TABLE_WINDOW, OptionsScope::GlobalWindow),
            ] {
                if entry.scope & flag != 0 {
                    scope.reset_default(entry);
                }
            }
        }
        set_socket_path(c"".to_owned());
        Ok(Self {
            runtime: Some(Runtime::new()?),
            process: proc_start(c"command-test"),
            sockets: RefCell::new(Vec::new()),
        })
    }

    pub(crate) fn client(&self) -> ClientRef {
        let (socket, peer) = UnixStream::pair().unwrap();
        self.sockets.borrow_mut().push(peer);
        ClientRef::create(&self.process.downgrade(), socket.into())
    }

    pub(crate) fn disconnect(&mut self, client: ClientRef) {
        client.lost();
        drop(client);
        self.poll(Some(Duration::ZERO)).unwrap();
    }
}

impl Deref for TestRuntime {
    type Target = Runtime;

    fn deref(&self) -> &Self::Target {
        self.runtime.as_ref().unwrap()
    }
}

impl DerefMut for TestRuntime {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.runtime.as_mut().unwrap()
    }
}

impl Drop for TestRuntime {
    fn drop(&mut self) {
        while let Some(client) = ClientRegistry::first() {
            client.lost();
        }
        shutdown_runtime(self.runtime.take().unwrap());
    }
}
