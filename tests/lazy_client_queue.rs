use std::cell::Cell;
use std::rc::Rc;
use tiri_core::actions::sources::compile;
use tiri_core::actions::{run, Context};
use tiri_core::reactor::enqueue;

#[test]
fn scripting_attaches_to_a_client_created_by_core_before_initialization() {
    let mut runtime = tiri_core::reactor::TestRuntime::new().unwrap();
    let client = tiri_core::server_client::queue_test_clients::with_queue();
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
}
