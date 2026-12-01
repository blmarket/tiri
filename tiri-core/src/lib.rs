#![feature(local_waker)]
#![allow(dead_code)]
#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(non_upper_case_globals)]
#![allow(static_mut_refs)]
#![allow(unused_assignments)]
#![allow(unused_mut)]
#![allow(clippy::eq_op)]
#![allow(clippy::self_assignment)]
#![allow(clippy::while_immutable_condition)]

mod alerts;
pub mod arguments;
mod bracketed_paste;
pub mod cfg;
mod ffi;
#[allow(unused_imports)]
pub mod compat {
    pub(crate) mod fdforkpty;
    pub mod getprogname;
    pub mod imsg;
    pub(crate) mod setproctitle;
    pub mod strtod;
    pub mod strtonum;
    #[cfg(target_os = "linux")]
    pub mod systemd;
    pub(crate) mod unvis;
    pub(crate) mod vis;
}
pub mod control;
mod control_notify;
pub mod environ;
pub mod events;
pub mod events_payload;
pub mod file;
pub mod format;
mod format_draw;
mod fuzzy;
pub mod grid;
pub mod hooks;
pub mod hyperlinks;
mod input;
pub mod input_keys;
pub mod job;
pub mod json;
pub mod key_string;
pub mod log;
pub mod menu;
mod mode_tree;
pub mod monitor;
pub mod names;
pub mod options;
mod osdep;
pub mod paste;
mod plugin;
pub mod r#proc;
pub mod prompt;
pub mod prompt_history;
pub mod regsub;
pub mod resize;
pub mod screen;
mod screen_redraw;
pub mod screen_write;
pub mod server;
pub mod server_acl;
pub mod server_client;
pub mod server_fn;
pub mod session;
mod session_group;
pub mod shared;
pub mod sort;
mod spawn;
pub mod status;
pub mod style;
pub mod text;
pub mod tmux;
pub mod tty;
pub mod wait;
pub mod window;
mod window_border;
pub mod window_buffer;
pub mod window_client;
pub mod window_clock;
pub mod window_copy;
pub mod window_customize;
pub mod window_pane;
pub mod window_panes;
pub mod window_switch;
pub mod window_tree;
pub mod window_visible;
pub mod winlink;

pub mod reactor;

pub mod actions;

pub mod bindings;
