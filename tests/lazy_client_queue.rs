use std::cell::Cell;
use std::os::unix::net::UnixStream;
use std::rc::Rc;
use tiri_core::actions::sources::compile;
use tiri_core::actions::{run, Context};
use tiri_core::r#proc::proc_start;
use tiri_core::reactor::{enqueue, shutdown_runtime};
use tiri_core::server_client::Client as _;
use tiri_core::shared::client::ClientRef;
use tiri_core::tiri_rt::Runtime;
use tiri_core::tmux::set_socket_path;

#[test]
fn scripting_attaches_to_a_client_created_by_core_before_initialization() {
    let mut runtime = Runtime::new().unwrap();
    set_socket_path(c"".to_owned());
    let process = proc_start(c"lazy-client-test");
    let (socket, _peer) = UnixStream::pair().unwrap();
    let client = ClientRef::create(&process.downgrade(), socket.into());
    tiri::initialize();
    let program = compile(c"wait-for -S lazy-client").expect("parse");
    let context = Context::new(Rc::downgrade(&client), None, None, 0);
    let ran = Rc::new(Cell::new(false));
    let observed = ran.clone();
    enqueue(Some(&client), async move {
        assert!(run(program, context).await.is_ok());
        observed.set(true);
    });
    runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
    assert!(ran.get());
    client.lost();
    drop(client);
    shutdown_runtime(runtime);
}
