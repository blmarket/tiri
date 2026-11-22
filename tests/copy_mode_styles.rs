//! Conformance tests verifying that copy-mode option changes take effect while
//! a pane is already in copy mode.

#![cfg(unix)]

mod common;

use common::{Screen, Server};

const RED: Option<u8> = Some(1);
const GREEN: Option<u8> = Some(2);

fn start_pane_with_lines(lines: &[&str]) -> Server {
    let server = Server::new();
    let body = lines.join("\\n");
    let command = format!("printf '{body}\\n'; sleep 60");
    server.success(&["new-session", "-d", "-x", "80", "-y", "10", &command]);
    server.success(&["set", "-g", "window-size", "manual"]);
    server.success(&["set", "-g", "status", "off"]);

    let expected_first = lines[0];
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let captured = server.success(&["capture-pane", "-p", "-S", "0"]);
        if captured.starts_with(expected_first) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "pane output did not appear: {captured:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    server
}

fn token_has_fg(screen: &Screen, row: usize, token: &str, fg: Option<u8>) -> bool {
    let Some(col) = screen.find(row, token) else {
        return false;
    };
    let len = token.chars().count();
    (col..col + len).all(|x| screen.cells[row][x].fg == fg)
}

#[test]
fn copy_mode_position_style_updates_while_in_copy_mode() {
    let server = start_pane_with_lines(&["alpha", "beta", "gamma", "delta"]);
    server.success(&["set", "-gw", "copy-mode-position-style", "fg=red"]);

    let mut client = server.attach_terminal(80, 10);
    server.success(&["copy-mode"]);

    client.wait_screen(|screen| token_has_fg(screen, 0, "[0/0]", RED));

    server.success(&["set", "-gw", "copy-mode-position-style", "fg=green"]);
    server.success(&["send-keys", "-X", "cursor-up"]);

    client.wait_screen(|screen| token_has_fg(screen, 0, "[0/0]", GREEN));
}

#[test]
fn copy_mode_match_style_updates_while_in_copy_mode() {
    let server = start_pane_with_lines(&["header", "needle first", "needle second", "tail"]);
    server.success(&["set", "-gw", "copy-mode-position-style", "default"]);
    server.success(&["set", "-gw", "copy-mode-match-style", "fg=red"]);
    server.success(&["set", "-gw", "copy-mode-current-match-style", "fg=red"]);

    let mut client = server.attach_terminal(80, 10);
    server.success(&["copy-mode"]);
    server.success(&["send-keys", "-X", "search-backward", "needle"]);

    client.wait_screen(|screen| token_has_fg(screen, 2, "needle", RED));

    server.success(&["set", "-gw", "copy-mode-match-style", "fg=green"]);
    server.success(&["set", "-gw", "copy-mode-current-match-style", "fg=green"]);
    server.success(&["send-keys", "-X", "search-again"]);

    client.wait_screen(|screen| token_has_fg(screen, 1, "needle", GREEN));
}

#[test]
fn copy_mode_line_numbers_mode_updates_while_in_copy_mode() {
    let server = start_pane_with_lines(&["row0", "row1", "row2", "row3", "row4"]);
    server.success(&["set", "-gw", "copy-mode-position-style", "default"]);
    server.success(&["set", "-gw", "copy-mode-line-numbers", "absolute"]);

    let mut client = server.attach_terminal(80, 10);
    server.success(&["copy-mode"]);
    server.success(&["send-keys", "-X", "top-line"]);
    server.success(&["send-keys", "-X", "cursor-down"]);
    server.success(&["send-keys", "-X", "cursor-down"]);

    // Cursor is on row 2 (1-based line 3). Absolute mode shows 1, 2, 3 on rows 0..3.
    client.wait_screen(|screen| {
        screen.row(0).trim_start().starts_with("1 row0")
            && screen.row(1).trim_start().starts_with("2 row1")
            && screen.row(2).trim_start().starts_with("3 row2")
    });

    // Switch to relative mode (same gutter width) while staying in copy mode.
    server.success(&["set", "-gw", "copy-mode-line-numbers", "relative"]);
    server.success(&["send-keys", "-X", "cursor-up"]);

    // Cursor is now on row 1 (1-based line 2); row 0 is 1 line above, row 2 is 1 line below.
    client.wait_screen(|screen| {
        screen.row(0).trim_start().starts_with("1 row0")
            && screen.row(2).trim_start().starts_with("1 row2")
    });
}
