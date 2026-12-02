//! Authoritative declarations shared by the translated C modules.
//!
//! Anonymous header types are named by their owning fields, never by their
//! translation-unit-local C2Rust suffix. Implementation-only types stay local.
//! Frozen fixtures verify the translated C ABI before and after migration.

pub mod abi;
pub(crate) mod alerts;
pub(crate) mod borders;
pub mod client;
pub(crate) mod colour;
pub(crate) mod control;
pub(crate) mod control_character;
pub(crate) mod display;
pub mod environment;
pub mod errno;
pub(crate) mod event;
pub(crate) mod events;
pub mod format;
pub mod grid;
pub(crate) mod hyperlinks;
pub(crate) mod input;
pub mod job;
pub(crate) mod json;
pub mod key;
pub mod layout;
pub mod limits;
pub mod menu;
pub(crate) mod mouse;
pub mod pane;
pub(crate) mod paste;
pub mod posix_io;
pub mod process;
pub mod prompt;
pub mod rc;
pub(crate) mod redraw;
pub(crate) mod screen;
pub(crate) mod screen_write;
pub mod session;
pub mod signal;
pub mod sort;
pub mod spawn;
pub mod status;
pub mod style;
pub mod target;
pub mod terminal;
pub(crate) mod time;
pub mod tree;
pub(crate) mod tty;
pub mod utf8;
pub mod vis;
pub mod window;
