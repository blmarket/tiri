#[test]
fn repeated_initialization_preserves_the_scripting_catalog() {
    tiri::initialize();
    let names = tiri_core::actions::command_names();
    assert_eq!(names.len(), 89);
    tiri::initialize();
    assert_eq!(names, tiri_core::actions::command_names());
}

#[test]
fn process_exit_reports_its_status_to_a_sessionless_waiter_and_resumes_it() {
    tiri::initialize();
    tiri_core::window_pane::wait_close_tests::process_exit_reports_its_status_to_a_sessionless_waiter_and_resumes_it();
}

#[test]
fn destroying_a_waited_pane_before_its_exit_reports_sighup() {
    tiri::initialize();
    tiri_core::window_pane::wait_close_tests::destroying_a_waited_pane_before_its_exit_reports_sighup();
}

#[test]
fn a_cancelled_waiter_keeps_an_exited_pane_until_its_status_is_ready() {
    tiri::initialize();
    tiri_core::window_pane::wait_close_tests::a_cancelled_waiter_keeps_an_exited_pane_until_its_status_is_ready();
}

#[test]
fn input_ending_with_its_pane_resumes_the_command() {
    tiri::initialize();
    tiri_core::window_pane::input_wait_tests::input_ending_with_its_pane_resumes_the_command();
}

#[test]
fn input_ending_after_its_pane_is_gone_exits_the_client_and_parks() {
    tiri::initialize();
    tiri_core::window_pane::input_wait_tests::input_ending_after_its_pane_is_gone_exits_the_client_and_parks();
}

#[test]
fn a_dead_file_client_parks_without_exiting() {
    tiri::initialize();
    tiri_core::window_pane::input_wait_tests::a_dead_file_client_parks_without_exiting();
}

#[test]
fn dropping_a_lost_client_drops_its_suspended_future() {
    tiri::initialize();
    tiri_core::server_client::lost_queue_tests::dropping_a_lost_client_drops_its_suspended_future();
}

#[test]
fn a_completed_future_may_release_its_own_client() {
    tiri::initialize();
    tiri_core::server_client::lost_queue_tests::a_completed_future_may_release_its_own_client();
}

#[test]
fn a_body_may_release_its_own_client_while_polled() {
    tiri::initialize();
    tiri_core::server_client::lost_queue_tests::a_body_may_release_its_own_client_while_polled();
}

#[test]
fn dropping_a_lost_client_cancels_a_file_backed_wait() {
    tiri::initialize();
    tiri_core::server_client::lost_queue_tests::dropping_a_lost_client_cancels_a_file_backed_wait();
}

#[test]
fn a_client_retired_inside_a_callback_is_freed_from_dispatch() {
    tiri::initialize();
    tiri_core::server_client::lost_queue_tests::a_client_retired_inside_a_callback_is_freed_from_dispatch();
}

#[test]
fn retiring_a_lost_client_cancels_its_suspended_item_from_dispatch() {
    tiri::initialize();
    tiri_core::server_client::lost_queue_tests::retiring_a_lost_client_cancels_its_suspended_item_from_dispatch();
}

#[test]
fn runtime_shutdown_releases_a_pending_retirement() {
    tiri::initialize();
    tiri_core::server_client::lost_queue_tests::runtime_shutdown_releases_a_pending_retirement();
}

#[test]
fn local_completion_can_be_cancelled_after_runtime_shutdown() {
    tiri::initialize();
    tiri_core::file::completion_tests::local_completion_can_be_cancelled_after_runtime_shutdown();
}

#[test]
fn dropping_a_lost_client_cancels_its_local_write() {
    tiri::initialize();
    tiri_core::file::completion_tests::dropping_a_lost_client_cancels_its_local_write();
}

#[test]
fn a_dead_file_client_leaves_its_command_blocked() {
    tiri::initialize();
    tiri_core::file::completion_tests::a_dead_file_client_leaves_its_command_blocked();
}

#[test]
fn cfg_done_resumes_the_waiting_startup_client() {
    tiri::initialize();
    tiri_core::cfg::cfg_wait_tests::cfg_done_resumes_the_waiting_startup_client();
}

#[test]
fn the_startup_client_does_not_wait_for_a_finished_config() {
    tiri::initialize();
    tiri_core::cfg::cfg_wait_tests::the_startup_client_does_not_wait_for_a_finished_config();
}

#[test]
fn a_freed_startup_client_is_not_retained_and_cfg_done_skips_it() {
    tiri::initialize();
    tiri_core::cfg::cfg_wait_tests::a_freed_startup_client_is_not_retained_and_cfg_done_skips_it();
}
