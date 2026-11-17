//! Pane implementation. Window state is accessed through the Window trait.
use crate::options::OptionsScope;
use crate::screen_write::screen_write_stop;
use crate::server_client::ClientRegistry;
use crate::session::Session;
use crate::shared::client::ClientRef;
use crate::shared::window::WindowRef;
use crate::shared::window::WindowWeak;
use crate::window::Window;
use std::os::fd::AsFd;
use std::time::Duration;
mod api;
mod border;
mod capture;
mod format;
mod input;
mod keys;
mod lifecycle;
mod mode_visuals;
mod model;
mod mouse;
mod process;
pub(crate) mod process_status;
mod pty;
mod render;
mod sort;
mod spawning;
pub(crate) use format::format_without_pane;
pub use model::window_pane;
mod pane_sync;
use self::input::{input_parse_buffer, input_parse_pane};
use crate::actions::mouse_at;
use crate::arguments::{args, args_has};
use crate::compat::strtonum::strtonum;
use crate::events::{events_fire, events_fire_pane};
use crate::events_payload::{
    event_payload_create, event_payload_set_int, event_payload_set_pane, event_payload_set_string,
    event_payload_set_target, event_payload_set_uint, event_payload_set_window,
};
use crate::file::{file_cancel, file_read_wait, FileOutcome};
use crate::format::bytes::write_cstr;
use crate::grid::grid_cells_look_equal;
use crate::grid::view::grid_view_string_cells_bytes;
use crate::input_keys::input_key_pane;
use crate::log::{fatal, fatalx, log_bytes, log_cstr_n, log_debug};
use crate::options::options_get_number;
use crate::prompt::{
    prompt_closed, prompt_create, prompt_free, prompt_incremental_start, prompt_key, prompt_mouse,
    prompt_set_options, prompt_type_string, prompt_update,
};
use crate::reactor::BufferEvent;
use crate::reactor::{bufferevent_disable, bufferevent_enable, bufferevent_new, bufferevent_write};
use crate::screen::{
    screen_get_default_cursor, screen_init, screen_resize, screen_set_default_cursor,
    screen_set_title,
};
pub use api::WindowPane;
use tiri_sys::fnmatch;
use tiri_sys::regex::RegexStorage;

use crate::server::{marked_pane, server_check_marked};
use crate::server_client::Client;
use crate::server_fn::{
    server_destroy_pane, server_kill_pane, server_redraw_window, server_redraw_window_borders,
    server_status_window, server_unzoom_window,
};
use crate::shared::pane::window_pane_tree;
use crate::shared::prompt::prompt_create_data;
use crate::spawn::spawn_editor_finish;
use crate::status::status_at_line;
use crate::style::colour::{
    colour_palette_from_option, colour_palette_get, colour_palette_init, colour_totheme,
};
use crate::style::{style_ranges_init, style_set_scrollbar_style_from_option};
use crate::tmux::setblocking;
use crate::window_copy::{window_copy_mode, window_view_mode};
use std::cell::RefCell;
use std::ffi::{CStr, CString};
use std::os::unix::process::ExitStatusExt;
use std::rc::{Rc, Weak};
use tiri_buffer::SegmentedBuf;

use crate::actions::Target;
use crate::options::options;
use crate::shared::abi::{pid_t, size_t, u_char, u_int, uint64_t};
use crate::shared::client::{client_file, client_file_cb};
use crate::shared::client::{CLIENT_DEAD, CLIENT_EXITED, CLIENT_UNATTACHEDFLAGS};
use crate::shared::colour::{THEME_DARK, THEME_LIGHT, THEME_UNKNOWN, client_theme};
use crate::shared::event::{Timer, bufferevent_data_callback, bufferevent_event_callback};
use crate::shared::event::{EV_READ, EV_WRITE};
use crate::shared::grid::{grid_cell, utf8_data};
use crate::shared::input::input_ctx;
use crate::shared::key::{
    KEYC_MASK_FLAGS, KEYC_MASK_KEY, KEYC_MASK_TYPE, KEYC_MOUSE, KEYC_PASTE_END, KEYC_PASTE_START,
    KEYC_TYPE_FUNCTION, KEYC_TYPE_MOUSEMOVE, KEYC_TYPE_TRIPLECLICK, key_code,
};
use crate::shared::layout::layout_geometry;
use crate::shared::layout::{PANE_LINES_NONE, pane_lines};
use crate::shared::limits::UINT_MAX;
use crate::shared::mouse::{mouse_event, MOUSE_BUTTON_1, MOUSE_MASK_BUTTONS, MOUSE_MASK_DRAG};
use crate::shared::pane::{
    pane_output_data, window_pane_offset, window_pane_resize, window_pane_resizes, PANE_CHANGED,
    PANE_DESTROYED, PANE_EMPTY, PANE_EXITED, PANE_FOCUSED, PANE_INPUTOFF, PANE_REDRAW,
    PANE_REDRAWSCROLLBAR, PANE_SCROLLBARS_ALWAYS, PANE_SCROLLBARS_AUTOHIDE, PANE_SCROLLBARS_LEFT,
    PANE_SCROLLBARS_MODAL, PANE_STATUS_BOTTOM, PANE_STATUS_OFF, PANE_STATUS_TOP, PANE_STYLECHANGED,
    PANE_THEMECHANGED, PANE_UNSEENCHANGES,
};
use crate::shared::pane::{window_pane_modes, window_pane_prompt, PaneScreenSource};
use crate::shared::posix_io::FNM_CASEFOLD;
use crate::shared::posix_terminal::winsize;
use crate::shared::prompt::{
    PROMPT_KEY_CLOSE, PROMPT_KEY_NOT_HANDLED, PROMPT_TYPE_INVALID, prompt_key_result, prompt_type,
};
use crate::shared::prompt::{prompt_free_cb, prompt_result, PROMPT_CLOSE};
use crate::shared::screen::{screen, MODE_BRACKETPASTE, MODE_FOCUSON, MODE_THEME_UPDATES};
use crate::shared::spawn::spawn_editor_state;
use crate::shared::status::status_prompt_input_cb;
use crate::shared::style::style_range;
pub use crate::shared::window::{window_mode, window_mode_entry, winlink};
use crate::shared::window::{
    WINDOW_MODE_HIDE_PANE_STATUS, WINDOW_MODE_HIDE_SCROLLBARS, WINDOW_MODE_NO_STACK,
    WINDOW_MODE_ZOOM, WINDOW_PANE_NO_MODE,
};
use libc::{REG_EXTENDED, REG_ICASE, SIGHUP};

pub(super) struct PaneWaiter {
    client: crate::shared::client::ClientWeak,
    done: crate::tiri_rt::oneshot::Sender<()>,
}

impl PaneWaiter {
    pub(super) fn pair(
        client: crate::shared::client::ClientWeak,
    ) -> (Self, impl std::future::Future<Output = ()> + 'static) {
        let (done, receiver) = crate::tiri_rt::oneshot::channel();
        let wait = async move {
            if receiver.await.is_none() {
                std::future::pending::<()>().await;
            }
        };
        (Self { client, done }, wait)
    }

    #[cfg(feature = "test-support")]
    pub(super) fn is_cancelled(&self) -> bool {
        self.done.is_closed()
    }

    pub(super) fn finish(self, status: i32) {
        if let Some(client) = self.client.upgrade() {
            if client.attached_session().upgrade().is_none() {
                client.set_return_value(status);
            }
        }
        let _ = self.done.send(());
    }
}

struct window_pane_input_data {
    client: Option<ClientRef>,
    wp: u_int,
    file: Weak<std::cell::RefCell<client_file>>,
}

impl window_pane_input_data {
    fn into_callback(self: Box<Self>) -> client_file_cb {
        Some(Box::new(move |event| {
            window_pane_input_callback(&self, event.buffer.expect("read callback buffer"));
        }))
    }
}

thread_local! {
    static WINDOW_PANES: std::cell::RefCell<window_pane_tree> = const {
        std::cell::RefCell::new(window_pane_tree {
            storage: std::collections::BTreeMap::new(),
        })
    };
    static NEXT_WINDOW_PANE_ID: std::cell::Cell<u_int> = const { std::cell::Cell::new(0) };
    static NEXT_ACTIVE_POINT: std::cell::Cell<u_int> = const { std::cell::Cell::new(0) };
}

/// The pane index owns the strong pane records. Each call borrows it only for
/// its own duration and returns owned values, so removed owners are dropped
/// by the caller after the borrow has ended.
impl window_pane_tree {
    /// An existing entry for the same id wins and is returned.
    pub fn insert(
        pane: Rc<std::cell::RefCell<window_pane>>,
    ) -> Option<Rc<std::cell::RefCell<window_pane>>> {
        let id = pane.borrow().id;
        WINDOW_PANES.with_borrow_mut(|tree| match tree.storage.entry(id) {
            std::collections::btree_map::Entry::Occupied(entry) => Some(entry.get().clone()),
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(pane);
                None
            }
        })
    }

    /// Removes and returns the indexed owner only if it is `pane_owner`.
    pub fn remove(
        pane_owner: &Rc<std::cell::RefCell<window_pane>>,
    ) -> Option<Rc<std::cell::RefCell<window_pane>>> {
        let id = pane_owner.borrow().id;
        WINDOW_PANES.with_borrow_mut(|tree| {
            if !tree
                .storage
                .get(&id)
                .is_some_and(|owner| Rc::ptr_eq(owner, pane_owner))
            {
                return None;
            }
            tree.storage.remove(&id)
        })
    }

    pub fn find(id: u_int) -> Option<Rc<std::cell::RefCell<window_pane>>> {
        WINDOW_PANES.with_borrow(|tree| tree.storage.get(&id).cloned())
    }

    /// Retains every registered pane so callers may iterate while panes are
    /// destroyed.
    pub fn snapshot() -> Vec<Rc<std::cell::RefCell<window_pane>>> {
        WINDOW_PANES.with_borrow(|tree| tree.storage.values().cloned().collect())
    }

    fn alloc_id() -> u_int {
        NEXT_WINDOW_PANE_ID.with(|next| {
            let id = next.get();
            next.set(id.wrapping_add(1));
            id
        })
    }

    /// Returns the current activity point and advances it.
    pub fn next_active_point() -> u_int {
        NEXT_ACTIVE_POINT.with(|next| {
            let point = next.get();
            next.set(point.wrapping_add(1));
            point
        })
    }

    #[cfg(test)]
    pub(crate) fn peek_active_point() -> u_int {
        NEXT_ACTIVE_POINT.with(std::cell::Cell::get)
    }
}

fn window_fire_pane_moved(
    wp_owner: &Rc<std::cell::RefCell<window_pane>>,
    old_w_owner: &WindowRef,
    mut old_idx: ::core::ffi::c_int,
    new_w_owner: &WindowRef,
    mut new_idx: ::core::ffi::c_int,
) {
    let mut fs: Target = Target {
        flags: 0,
        s: std::rc::Weak::new(),
        wl: refbox::Weak::new(),
        w: WindowWeak::new(),
        wp: std::rc::Weak::new(),
        idx: 0,
    };
    let mut ep = event_payload_create();
    fs = crate::shared::target::Target::from_pane(wp_owner, 0 as ::core::ffi::c_int)
        .unwrap_or_else(|| Target::clear_state(0 as ::core::ffi::c_int));
    event_payload_set_target(&mut ep, &fs);
    event_payload_set_pane(&mut ep, c"pane", Rc::clone(wp_owner));
    event_payload_set_window(&mut ep, c"window", WindowRef::clone(new_w_owner));
    event_payload_set_window(&mut ep, c"old_window", WindowRef::clone(old_w_owner));
    event_payload_set_window(&mut ep, c"new_window", WindowRef::clone(new_w_owner));
    if old_idx != -(1 as ::core::ffi::c_int) {
        event_payload_set_int(&mut ep, c"old_window_index", old_idx);
    }
    if new_idx != -(1 as ::core::ffi::c_int) {
        event_payload_set_int(&mut ep, c"window_index", new_idx);
        event_payload_set_int(&mut ep, c"new_window_index", new_idx);
    }
    events_fire(c"pane-moved", ep);
}

fn window_fire_pane_mode_changed(
    name: &CStr,
    wp_owner: &Rc<std::cell::RefCell<window_pane>>,
    previous: Option<&CStr>,
    current: Option<&CStr>,
    mut entered: ::core::ffi::c_int,
) {
    let mut fs: Target = Target {
        flags: 0,
        s: std::rc::Weak::new(),
        wl: refbox::Weak::new(),
        w: WindowWeak::new(),
        wp: std::rc::Weak::new(),
        idx: 0,
    };
    let mut ep = event_payload_create();
    fs = crate::shared::target::Target::from_pane(wp_owner, 0 as ::core::ffi::c_int)
        .unwrap_or_else(|| Target::clear_state(0 as ::core::ffi::c_int));
    event_payload_set_target(&mut ep, &fs);
    event_payload_set_pane(&mut ep, c"pane", std::rc::Rc::clone(wp_owner));
    let window = wp_owner.borrow().window_handle().expect("live window");
    event_payload_set_window(&mut ep, c"window", window);
    if let Some(current) = current {
        event_payload_set_string(&mut ep, c"current_mode", |out| write_cstr(out, current));
    }
    if let Some(previous) = previous {
        event_payload_set_string(&mut ep, c"previous_mode", |out| write_cstr(out, previous));
    }
    event_payload_set_int(&mut ep, c"mode_entered", entered);
    events_fire(name, ep);
}

fn window_fire_pane_prompt(
    name: &CStr,
    wp_owner: &Rc<std::cell::RefCell<window_pane>>,
    mut type_0: prompt_type,
) {
    let mut fs: Target = Target {
        flags: 0,
        s: std::rc::Weak::new(),
        wl: refbox::Weak::new(),
        w: WindowWeak::new(),
        wp: std::rc::Weak::new(),
        idx: 0,
    };
    let type_string = prompt_type_string(type_0);
    let mut ep = event_payload_create();
    fs = crate::shared::target::Target::from_pane(wp_owner, 0 as ::core::ffi::c_int)
        .unwrap_or_else(|| Target::clear_state(0 as ::core::ffi::c_int));
    event_payload_set_target(&mut ep, &fs);
    event_payload_set_pane(&mut ep, c"pane", std::rc::Rc::clone(wp_owner));
    let window = wp_owner.borrow().window_handle().expect("live window");
    event_payload_set_window(&mut ep, c"window", window);
    event_payload_set_string(&mut ep, c"prompt_type", |out| {
        out.write_all(type_string.to_bytes())
    });
    events_fire(name, ep);
}

fn window_pane_destroy_ready(wp_owner: &Rc<std::cell::RefCell<window_pane>>) -> ::core::ffi::c_int {
    let wp = wp_owner.borrow();
    if wp.pipe_event.is_alive()
        && wp
            .pipe_event
            .with_stream(|event| !event.output.is_empty())
            .unwrap_or(false)
    {
        return 0 as ::core::ffi::c_int;
    }
    if wp
        .fd
        .as_ref()
        .and_then(|fd| tiri_sys::bytes_available(std::os::fd::AsFd::as_fd(fd)).ok())
        .is_some_and(|n| n > 0)
    {
        return 0 as ::core::ffi::c_int;
    }
    if !wp.flags & PANE_EXITED != 0 {
        return 0 as ::core::ffi::c_int;
    }
    if wp.wait_close.is_some() && wp.exit_status.is_none() {
        return 0 as ::core::ffi::c_int;
    }
    if wp.editor.is_some() && wp.exit_status.is_none() {
        return 0 as ::core::ffi::c_int;
    }
    1 as ::core::ffi::c_int
}

fn window_pane_send_resize(wp: &window_pane, sx: u_int, sy: u_int) {
    let mut ws: winsize = winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    if wp.fd.is_none() {
        return;
    }
    log_debug(format_args!(
        "{}: %{} resize to {},{}",
        "window_pane_send_resize",
        { wp.id },
        { sx },
        { sy }
    ));
    ws.ws_col = sx as ::core::ffi::c_ushort;
    ws.ws_row = sy as ::core::ffi::c_ushort;
    let parent = wp.window.upgrade().expect("live pane parent");
    let (xpixel, ypixel) = parent.cell_size();
    drop(parent);
    ws.ws_xpixel = xpixel.wrapping_mul(ws.ws_col as u_int) as ::core::ffi::c_ushort;
    ws.ws_ypixel = ypixel.wrapping_mul(ws.ws_row as u_int) as ::core::ffi::c_ushort;
    if let Err(error) =
        crate::shared::terminal::set_size(wp.fd.as_ref().expect("pane descriptor").as_fd(), &ws)
    {
        fatal(&error, |out| out.write_all(b"ioctl failed"));
    }
}

fn window_pane_index(pane: &Rc<std::cell::RefCell<window_pane>>) -> Option<u32> {
    let window = pane.borrow().window_handle()?;
    window.pane_index(&Rc::downgrade(pane))
}

fn window_pane_printable_flags(
    wp_owner: &Rc<std::cell::RefCell<window_pane>>,
) -> std::ffi::CString {
    let window = wp_owner.borrow().window_handle().expect("live window");
    let mut flags = Vec::new();
    if window.active_pane().ptr_eq(&Rc::downgrade(wp_owner)) {
        flags.push(b'*');
    }
    if window.last_active_pane().ptr_eq(&Rc::downgrade(wp_owner)) {
        flags.push(b'-');
    }
    if window.zoomed_pane().ptr_eq(&Rc::downgrade(wp_owner)) {
        flags.push(b'Z');
    }
    std::ffi::CString::new(flags).expect("pane flags contain no NUL")
}

fn window_pane_find_by_id_str(s: &CStr) -> Option<Rc<std::cell::RefCell<window_pane>>> {
    if s.to_bytes().first() != Some(&b'%') {
        return None;
    }
    let Ok(id) = strtonum(&s[1..], 0, UINT_MAX as i64) else {
        return None;
    };
    let id = id as u_int;
    window_pane_find_by_id(id)
}

fn window_pane_find_by_id(id: u_int) -> Option<Rc<std::cell::RefCell<window_pane>>> {
    window_pane_tree::find(id)
}

/// Retain a live pane for an operation through a nonowning model link.
/// Logical destruction invalidates observers even if another owner keeps the
/// allocation alive. This is not an accessor for final-drop cleanup.
fn window_pane_upgrade(
    pane: &std::rc::Weak<std::cell::RefCell<window_pane>>,
) -> Option<std::rc::Rc<std::cell::RefCell<window_pane>>> {
    let owner = pane.upgrade()?;
    if owner.borrow().flags & PANE_DESTROYED != 0 {
        return None;
    }
    Some(owner)
}

fn window_pane_mode_push(
    wp: &mut window_pane,
    entry: refbox::RefBox<window_mode_entry>,
) -> refbox::Weak<window_mode_entry> {
    let storage = &mut wp.modes;
    let weak = entry.downgrade();
    storage.push(entry);
    weak
}

fn window_pane_mode_remove(
    wp: &mut window_pane,
    wme: refbox::Weak<window_mode_entry>,
) -> Option<refbox::RefBox<window_mode_entry>> {
    let index = wp.modes.iter().position(|entry| wme.is(entry))?;
    Some(wp.modes.remove(index))
}

fn window_pane_mode_promote(wp: &mut window_pane, wme: refbox::Weak<window_mode_entry>) {
    if wp.active_mode_entry() == wme {
        return;
    }
    let Some(entry) = window_pane_mode_remove(wp, wme.clone()) else {
        return;
    };
    window_pane_mode_push(wp, entry);
}

fn window_pane_create(
    w_owner: &WindowRef,
    mut sx: u_int,
    mut sy: u_int,
    mut hlimit: u_int,
) -> Rc<std::cell::RefCell<window_pane>> {
    let owner = window_pane::new();
    {
        let mut wp = owner.borrow_mut();
        wp.window = WindowRef::downgrade(w_owner).clone();
        wp.options = Some(crate::options::options_create(Some(
            crate::options::OptionsScope::Window(WindowRef::downgrade(w_owner)),
        )));
        wp.flags = PANE_STYLECHANGED;
        wp.cmd_status = -(1 as ::core::ffi::c_int);
        wp.id = window_pane_tree::alloc_id();
    }
    window_pane_tree::insert(owner.clone());
    {
        let mut wp = owner.borrow_mut();
        wp.fd = None;
        wp.modes = window_pane_modes::default();
        wp.resize_queue = window_pane_resizes::default();
        wp.sx = sx;
        wp.sy = sy;
        wp.control_bg = -(1 as ::core::ffi::c_int);
        wp.control_fg = -(1 as ::core::ffi::c_int);
    }
    // The option lookups below borrow the pane's options through `scope`, so
    // the pane is not borrowed while they run.
    let scope = OptionsScope::Pane(Rc::downgrade(&owner));
    let mut scrollbar_style = owner.borrow().scrollbar_style;
    style_set_scrollbar_style_from_option(&mut scrollbar_style, &scope);
    owner.borrow_mut().scrollbar_style = scrollbar_style;
    let mut palette = std::mem::take(&mut owner.borrow_mut().palette);
    colour_palette_init(&mut palette);
    colour_palette_from_option(Some(&mut palette), &scope);
    owner.borrow_mut().palette = palette;
    {
        let mut wp = owner.borrow_mut();
        screen_init(&mut wp.base, sx, sy, hlimit);
        wp.screen_source = PaneScreenSource::Base;
    }
    window_pane_default_cursor(&owner);
    let mut wp = owner.borrow_mut();
    screen_init(&mut wp.status_screen, 1 as u_int, 1 as u_int, 0 as u_int);
    style_ranges_init(&mut wp.border_status_line.ranges);
    if let Ok(host) = tiri_sys::host_name() {
        screen_set_title(&mut wp.base, &host, 0 as ::core::ffi::c_int);
    }
    drop(wp);
    owner
}

fn window_pane_wait_finish(wp_owner: &Rc<std::cell::RefCell<window_pane>>) {
    let (waiter, retval) = {
        let mut wp = wp_owner.borrow_mut();
        let Some((_, waiter)) = wp.wait_close.take() else {
            return;
        };
        let retval = wp
            .exit_status
            .and_then(|status| status.code().or(status.signal().map(|signal| signal + 128)))
            .unwrap_or(128 + SIGHUP);
        (waiter, retval)
    };
    waiter.finish(retval);
}

fn window_pane_free_modes(pane_owner: &Rc<std::cell::RefCell<window_pane>>) {
    // The mode's free callback and the entry's drop may reach the pane, so
    // the pane is borrowed only to detach the entry.
    loop {
        let (wme, entry) = {
            let mut wp = pane_owner.borrow_mut();
            if wp.modes.is_empty() {
                break;
            }
            let wme = wp.active_mode_entry();
            let entry =
                window_pane_mode_remove(&mut wp, wme.clone()).expect("mode entry is owned by pane");
            let next = wp.active_mode_entry();
            wp.screen_source = if !next.is_alive() {
                PaneScreenSource::Base
            } else {
                PaneScreenSource::Mode(wp.active_mode_entry())
            };
            (wme, entry)
        };
        let free = wme.try_borrow().expect("live mode entry").mode.free;
        if let Some(free) = free {
            free(wme);
        }
        drop(entry);
    }
    pane_owner.borrow_mut().screen_source = PaneScreenSource::Base;
}

fn window_pane_scrollbar_timer(owner: &Rc<std::cell::RefCell<window_pane>>) {
    window_pane_scrollbar_hide(owner);
}

fn window_pane_scrollbar_auto_hide(wp: &window_pane) -> ::core::ffi::c_int {
    (((wp.window_handle().as_ref()).expect("live window")).scrollbar_mode()
        == PANE_SCROLLBARS_MODAL
        || ((wp.window_handle().as_ref()).expect("live window")).scrollbar_mode()
            == PANE_SCROLLBARS_AUTOHIDE) as ::core::ffi::c_int
}

fn window_pane_scrollbar_overlay_visible(wp: &window_pane) -> ::core::ffi::c_int {
    (window_pane_scrollbar_overlay(wp) != 0 && window_pane_scrollbar_visible(wp) != 0)
        as ::core::ffi::c_int
}

fn window_pane_scrollbar_redraw(pane_owner: &Rc<std::cell::RefCell<window_pane>>) {
    let flag = {
        let wp = pane_owner.borrow();
        if window_pane_scrollbar_visible(&wp) == 0 {
            return;
        }
        if window_pane_scrollbar_overlay_visible(&wp) != 0 {
            PANE_REDRAW
        } else {
            PANE_REDRAWSCROLLBAR
        }
    };
    pane_owner.borrow_mut().flags |= flag;
}

fn window_pane_scrollbar_redraw_visibility(pane_owner: &Rc<std::cell::RefCell<window_pane>>) {
    let window = pane_owner.borrow().window_handle().expect("pane window");
    window.invalidate_scene();
    pane_owner.borrow_mut().flags |= PANE_REDRAW;
    server_redraw_window(&window);
}

fn window_pane_destroy(pane_owner: &Rc<std::cell::RefCell<window_pane>>) {
    spawn_editor_finish(pane_owner);
    let owner = window_pane_tree::remove(pane_owner).expect("registered pane owner");
    pane_owner.borrow_mut().flags |= PANE_DESTROYED;
    window_pane_clear_prompt(&owner);
    window_pane_free_modes(&owner);
    pane_owner.clear_sync_dirty();
    // Resources are detached under the borrow and released after it: the
    // input context's drop reaches the pane.
    let (event, fd, ictx, pipe) = {
        let mut wp = pane_owner.borrow_mut();
        let event = std::mem::take(&mut wp.event);
        let fd = wp.fd.take();
        let ictx = wp.ictx.take();
        let pipe = std::mem::take(&mut wp.pipe_event);
        (event, fd, ictx, pipe)
    };
    event.free();
    drop(fd);
    if let Some(ictx) = ictx {
        drop(ictx);
    }
    pipe.free();
    let timers = {
        let mut wp = pane_owner.borrow_mut();
        let timers = [
            wp.resize_timer.take(),
            wp.sync_timer.take(),
            wp.sb_auto_timer.take(),
        ];
        wp.clear_resizes(false);
        timers
    };
    drop(timers);
    window_pane_wait_finish(pane_owner);
    drop(owner);
}

/// Output one read callback parses at most, reading what the pane already
/// has after each chunk, so one screen write covers a burst.
const PANE_READ_BATCH: usize = 65536;

fn window_pane_read_callback(owner: &Rc<std::cell::RefCell<window_pane>>) {
    let input = owner.borrow().event.clone();
    let mut write = None;
    let mut read = 0;
    loop {
        window_pane_consume_output(owner, &mut write);
        if read >= PANE_READ_BATCH {
            break;
        }
        match input.read_available() {
            Ok(count) if count > 0 => read += count,
            _ => break,
        }
    }
    if let Some(ctx) = write {
        screen_write_stop(ctx);
    }
    let event = owner.borrow().event.clone();
    let _ = event.with_stream(|event| {
        bufferevent_disable(event, EV_READ as ::core::ffi::c_short);
    });
}

/// Hand the pane's new output to its pipe and control clients, and parse it
/// into `write`.
fn window_pane_consume_output(
    owner: &Rc<std::cell::RefCell<window_pane>>,
    write: &mut Option<crate::shared::screen_write::screen_write_ctx<'static>>,
) {
    let (input, pipe, base, pipe_offset, has_pipe) = {
        let pane = owner.borrow();
        (
            pane.event.clone(),
            pane.pipe_event.clone(),
            pane.base_offset,
            pane.pipe_offset,
            pane.pipe_event.is_alive(),
        )
    };
    let size = input.input_len().unwrap_or(0);
    if has_pipe {
        let data = input
            .with_stream(|event| pane_output_data(&event.input, base, &pipe_offset))
            .unwrap_or_default();
        let new_size = data.len();
        if new_size > 0 as size_t {
            let _ = pipe.write(&data);
            window_pane_update_used_data(owner, |wp| &mut wp.pipe_offset, new_size);
        }
    }
    let id = owner.borrow().id;
    log_debug(format_args!("%{} has {} bytes", { id }, { size }));
    let mut registry_c_owner = ClientRegistry::first();
    while let Some(client) = registry_c_owner {
        client.control_write_output(owner);
        registry_c_owner = ClientRegistry::next(&client);
    }
    input_parse_pane(owner, write);
}

fn window_pane_error_callback(owner: &Rc<std::cell::RefCell<window_pane>>) {
    let id = owner.borrow().id;
    log_debug(format_args!("%{} error", { id }));
    owner.borrow_mut().flags |= PANE_EXITED;
    if window_pane_destroy_ready(owner) != 0 {
        server_destroy_pane(owner, 1);
    }
}

fn window_pane_set_event(wp_owner: &Rc<std::cell::RefCell<window_pane>>) {
    let read_observer = std::rc::Rc::downgrade(wp_owner);
    let error_observer = read_observer.clone();
    let pane = wp_owner.borrow();
    if let Some(pty) = &pane.fd {
        setblocking(pty.as_fd(), 0 as ::core::ffi::c_int);
    }
    let fd = pane
        .fd
        .as_ref()
        .map(|pty| pty.as_fd().try_clone_to_owned())
        .transpose()
        .unwrap_or_else(|error| fatal(&error, |out| out.write_all(b"dup failed")));
    let read = bufferevent_data_callback(move || {
        if let Some(owner) = read_observer.upgrade() {
            window_pane_read_callback(&owner);
        }
    });
    let error = bufferevent_event_callback(move |_, _| {
        if let Some(owner) = error_observer.upgrade() {
            window_pane_error_callback(&owner);
        }
    });
    let stream = bufferevent_new(fd, read, None, error)
        .unwrap_or_else(|_| fatalx(|out| out.write_all(b"out of memory")));
    drop(pane);
    wp_owner.borrow_mut().event = stream.clone();
    let ictx = input_init(
        Some(wp_owner),
        stream,
        crate::shared::input::InputPalette::Pane(std::rc::Rc::downgrade(wp_owner)),
        None,
    );
    // A replaced input context's drop reaches the pane.
    let old = wp_owner.borrow_mut().ictx.replace(ictx);
    drop(old);
    let event = wp_owner.borrow().event.clone();
    let _ = event.with_stream(|event| {
        bufferevent_enable(event, (EV_READ | EV_WRITE) as ::core::ffi::c_short);
    });
}

fn window_pane_resize(pane_owner: &Rc<std::cell::RefCell<window_pane>>, sx: u_int, sy: u_int) {
    let mut wme: refbox::Weak<window_mode_entry> = refbox::Weak::new();
    let mut fs: Target = Target {
        flags: 0,
        s: std::rc::Weak::new(),
        wl: refbox::Weak::new(),
        w: WindowWeak::new(),
        wp: std::rc::Weak::new(),
        idx: 0,
    };
    {
        let wp = pane_owner.borrow();
        if sx == wp.sx && sy == wp.sy {
            return;
        }
    }
    pane_owner.stop_sync();
    let (old_sx, old_sy) = {
        let mut wp = pane_owner.borrow_mut();
        let old_sx = wp.sx;
        let old_sy = wp.sy;
        wp.push_resize(window_pane_resize {
            sx,
            sy,
            osx: old_sx,
            osy: old_sy,
        });
        wp.sx = sx;
        wp.sy = sy;
        log_debug(format_args!(
            "{}: %{} resize {}x{}",
            "window_pane_resize",
            { wp.id },
            { sx },
            { sy }
        ));
        let reflow = wp.base.saved_grid.is_none() as ::core::ffi::c_int;
        screen_resize(&mut wp.base, sx, sy, reflow);
        wme = wp.active_mode_entry();
        (old_sx, old_sy)
    };
    let resize = if wme.is_alive() {
        wme.try_borrow().expect("live mode entry").mode.resize
    } else {
        None
    };
    if let Some(resize) = resize {
        resize(wme, sx, sy);
    }
    let mut ep = event_payload_create();
    fs = crate::shared::target::Target::from_pane(pane_owner, 0 as ::core::ffi::c_int)
        .unwrap_or_else(|| Target::clear_state(0 as ::core::ffi::c_int));
    event_payload_set_target(&mut ep, &fs);
    event_payload_set_pane(&mut ep, c"pane", std::rc::Rc::clone(pane_owner));
    let window = pane_owner.borrow().window_handle().expect("live window");
    event_payload_set_window(&mut ep, c"window", window);
    event_payload_set_uint(&mut ep, c"width", sx);
    event_payload_set_uint(&mut ep, c"height", sy);
    event_payload_set_uint(&mut ep, c"old_width", old_sx);
    event_payload_set_uint(&mut ep, c"old_height", old_sy);
    events_fire(c"pane-resized", ep);
}

fn window_pane_set_mode(
    pane_owner: &std::rc::Rc<std::cell::RefCell<window_pane>>,
    source_owner: Option<&std::rc::Rc<std::cell::RefCell<window_pane>>>,
    mode: &'static window_mode,
    fs: Option<&Target>,
    args: Option<&args>,
) -> ::core::ffi::c_int {
    let mut wme: refbox::Weak<window_mode_entry> = refbox::Weak::new();
    let name = Some(mode.name);
    let mut oname: Option<&'static CStr> = None;
    let mut entered_now = false;
    let active = pane_owner.borrow().active_mode();
    if let Some(active) = active {
        if std::ptr::eq(active, mode) {
            return 1 as ::core::ffi::c_int;
        }
        if active.flags & WINDOW_MODE_NO_STACK != 0 {
            window_pane_reset_mode(pane_owner);
        }
    }
    let active = pane_owner.borrow().active_mode();
    if let Some(active) = active {
        oname = Some(active.name);
    }
    let existing = pane_owner
        .borrow()
        .modes
        .iter()
        .find(|entry| std::ptr::eq(entry.try_borrow().expect("live mode entry").mode, mode))
        .map_or_else(refbox::Weak::new, refbox::RefBox::downgrade);
    if existing.is_alive() {
        wme = existing.clone();
        window_pane_mode_promote(&mut pane_owner.borrow_mut(), wme.clone());
    } else {
        let entry = refbox::RefBox::new(window_mode_entry {
            wp: std::rc::Rc::downgrade(pane_owner),
            swp: source_owner.map(std::rc::Rc::downgrade).unwrap_or_default(),
            mode,
            boxed_data: None,
            data_owner: None,
            prefix: 1,
            kill: 0,
            unzoom: false,
        });
        wme = window_pane_mode_push(&mut pane_owner.borrow_mut(), entry);
        let init = wme
            .try_borrow()
            .expect("live mode entry")
            .mode
            .init
            .expect("non-null function pointer");
        let entered = init(wme.clone(), fs, args);
        if !entered {
            let entry = window_pane_mode_remove(&mut pane_owner.borrow_mut(), wme.clone())
                .expect("mode entry is owned by pane");
            drop(entry);
            return 1 as ::core::ffi::c_int;
        }
        entered_now = true;
    }
    wme.try_borrow_mut().expect("live mode entry").kill = if let Some(args) = args {
        args_has(args, 'k' as i32 as u_char)
    } else {
        0 as ::core::ffi::c_int
    };
    {
        let mut wp = pane_owner.borrow_mut();
        wp.screen_source = PaneScreenSource::Mode(wp.active_mode_entry());
        assert!(wp.with_screen(|_| ()).is_some(), "active mode has a screen");
        wp.flags |= PANE_REDRAW | PANE_REDRAWSCROLLBAR | PANE_CHANGED;
    }
    let window = pane_owner.borrow().window_handle().expect("live window");
    window.refit();
    // A new mode zooms its pane with -Z, or without it for a mode that zooms
    // by default, now that the mode is installed: the zoom resizes the pane,
    // which reaches the mode.
    let flag = args.is_some_and(|args| args_has(args, b'Z') != 0);
    if entered_now && flag != (mode.flags & WINDOW_MODE_ZOOM != 0) {
        let unzoom = window.zoomed_pane().strong_count() == 0;
        wme.try_borrow_mut().expect("live mode entry").unzoom = unzoom;
        if unzoom && window.zoom(pane_owner) {
            server_redraw_window(&window);
        }
    }
    server_redraw_window_borders(&window);
    server_status_window(&window);
    drop(window);
    window_fire_pane_mode_changed(
        c"pane-mode-entered",
        pane_owner,
        oname,
        name,
        1 as ::core::ffi::c_int,
    );
    window_fire_pane_mode_changed(
        c"pane-mode-changed",
        pane_owner,
        oname,
        name,
        1 as ::core::ffi::c_int,
    );
    0 as ::core::ffi::c_int
}

fn window_pane_reset_mode(pane_owner: &Rc<std::cell::RefCell<window_pane>>) {
    let mut wme: refbox::Weak<window_mode_entry> = refbox::Weak::new();
    let mut next: refbox::Weak<window_mode_entry> = refbox::Weak::new();
    let mut kill_0: ::core::ffi::c_int = 0;
    if pane_owner.borrow().modes.is_empty() {
        return;
    }
    wme = pane_owner.borrow().active_mode_entry();
    let p = wme.try_borrow().expect("live mode entry").mode.name;
    kill_0 = wme.try_borrow().expect("live mode entry").kill;
    let unzoom = wme.try_borrow().expect("live mode entry").unzoom;
    // The mode's free callback and the entry's drop may reach the pane, so
    // the pane is borrowed only to detach the entry.
    let entry = {
        let mut wp = pane_owner.borrow_mut();
        let entry =
            window_pane_mode_remove(&mut wp, wme.clone()).expect("mode entry is owned by pane");
        next = wp.active_mode_entry();
        wp.screen_source = if !next.is_alive() {
            PaneScreenSource::Base
        } else {
            PaneScreenSource::Mode(wp.active_mode_entry())
        };
        entry
    };
    let free = wme.try_borrow().expect("live mode entry").mode.free;
    if let Some(free) = free {
        free(wme);
    }
    drop(entry);
    // A mode that zoomed its window unzooms it once it is gone: the unzoom
    // resizes the pane, which reaches the next mode.
    if unzoom {
        let window = pane_owner.borrow().window_handle();
        if let Some(window) = window {
            server_unzoom_window(&window);
        }
    }
    {
        let mut wp = pane_owner.borrow_mut();
        next = wp.active_mode_entry();
        wp.screen_source = if !next.is_alive() {
            PaneScreenSource::Base
        } else {
            PaneScreenSource::Mode(wp.active_mode_entry())
        };
    }
    if !next.is_alive() {
        pane_owner.borrow_mut().flags &= !PANE_UNSEENCHANGES;
        log_debug(format_args!("{}: no next mode", "window_pane_reset_mode"));
    } else {
        log_debug(format_args!(
            "{}: next mode is {}",
            "window_pane_reset_mode",
            crate::log::log_bytes(
                next.try_borrow()
                    .expect("live mode entry")
                    .mode
                    .name
                    .to_bytes()
            )
        ));
        let (sx, sy) = {
            let wp = pane_owner.borrow();
            assert!(
                wp.with_screen(|_| ()).is_some(),
                "restored mode has a screen"
            );
            (wp.sx, wp.sy)
        };
        let resize = next.try_borrow().expect("live mode entry").mode.resize;
        if let Some(resize) = resize {
            resize(next.clone(), sx, sy);
        }
    }
    let name = next
        .is_alive()
        .then(|| next.try_borrow().expect("live mode entry").mode.name);
    pane_owner.borrow_mut().flags |= PANE_REDRAW | PANE_REDRAWSCROLLBAR | PANE_CHANGED;
    let window = pane_owner.borrow().window_handle().expect("live window");
    window.refit();
    server_redraw_window_borders(&window);
    server_status_window(&window);
    drop(window);
    window_fire_pane_mode_changed(
        c"pane-mode-exited",
        pane_owner,
        Some(p),
        name,
        0 as ::core::ffi::c_int,
    );
    window_fire_pane_mode_changed(
        c"pane-mode-changed",
        pane_owner,
        Some(p),
        name,
        0 as ::core::ffi::c_int,
    );
    if kill_0 != 0 {
        server_kill_pane(pane_owner);
    }
}

fn window_pane_reset_mode_all(pane_owner: &Rc<std::cell::RefCell<window_pane>>) {
    while !pane_owner.borrow().modes.is_empty() {
        window_pane_reset_mode(pane_owner);
    }
}

fn window_pane_prompt_input_callback(
    data: &refbox::Weak<window_pane_prompt>,
    input: Option<&CStr>,
    key: prompt_key_result,
) -> prompt_result {
    let (client, callback) = {
        let Ok(mut state) = data.try_borrow_mut() else {
            return PROMPT_CLOSE;
        };
        // A lost client stays upgradable until its deferred free.
        (
            state.c.upgrade().filter(|c| !c.is_dead()),
            state.inputcb.take(),
        )
    };
    let Some(mut callback) = callback else {
        return PROMPT_CLOSE;
    };
    let result = callback(client.as_ref(), input, key);
    if let Ok(mut state) = data.try_borrow_mut() {
        state.inputcb = Some(callback);
    }
    result
}

fn window_pane_prompt_free_callback(
    data: &refbox::RefBox<crate::shared::pane::window_pane_prompt>,
) {
    let (wp_id, callback, inputcb) = {
        let mut state = data.try_borrow_mut().expect("prompt cleanup record");
        (state.wp_id, state.freecb.take(), state.inputcb.take())
    };
    if let Some(owner) = window_pane_find_by_id(wp_id) {
        let mut wp = owner.borrow_mut();
        if wp.prompt_data.is(data) {
            wp.prompt_data = refbox::Weak::new();
        }
    }
    if let Some(callback) = callback {
        callback();
    }
    drop(inputcb);
}

fn window_pane_set_prompt(
    pane_owner: &Rc<std::cell::RefCell<window_pane>>,
    client_owner: Option<&ClientRef>,
    fs: Option<&Target>,
    msg: &CStr,
    input: Option<&CStr>,
    mut inputcb: status_prompt_input_cb,
    mut freecb: prompt_free_cb,
    mut flags: ::core::ffi::c_int,
    mut type_0: prompt_type,
) {
    let session_owner = client_owner.and_then(|owner| owner.attached_session().upgrade());
    let mut pd = prompt_create_data::default();
    window_pane_clear_prompt(pane_owner);
    let wp_id = pane_owner.borrow().id;
    let wpp = refbox::RefBox::new(window_pane_prompt {
        wp_id,
        c: client_owner.map(Rc::downgrade).unwrap_or_default(),
        inputcb,
        freecb,
        type_0,
    });
    prompt_set_options(&mut pd, session_owner.as_ref());
    pd.fs = fs;
    pd.prompt = msg;
    pd.input = input;
    pd.type_0 = type_0;
    pd.flags = flags;
    let input_data = wpp.downgrade();
    let identity = input_data.clone();
    pd.inputcb = Some(Box::new(move |s, key| {
        window_pane_prompt_input_callback(&input_data, s, key)
    }));
    let free_data = wpp;
    pd.freecb = Some(Box::new(move || {
        window_pane_prompt_free_callback(&free_data)
    }));
    let prompt = prompt_create(pd);
    let prompt_observer = prompt.downgrade();
    let replaced = {
        let mut wp = pane_owner.borrow_mut();
        let replaced = wp.prompt.replace(prompt);
        wp.prompt_data = identity;
        wp.flags |= PANE_REDRAW;
        replaced
    };
    drop(replaced);
    let prompt = prompt_observer;
    prompt_incremental_start(&prompt);
    window_fire_pane_prompt(c"pane-prompt-opened", pane_owner, type_0);
}

fn window_pane_clear_prompt(owner: &Rc<std::cell::RefCell<window_pane>>) {
    let (prompt, wpp) = {
        let mut wp = owner.borrow_mut();
        (wp.prompt.take(), wp.prompt_data.clone())
    };
    let mut type_0: prompt_type = PROMPT_TYPE_INVALID;
    if let Some(prompt) = prompt {
        if !wpp.is_empty() {
            type_0 = wpp
                .try_borrow_mut()
                .expect("live pane prompt record")
                .type_0;
        }
        prompt_free(&prompt.downgrade());
        owner.borrow_mut().flags |= PANE_REDRAW;
        if !owner.borrow().flags & PANE_DESTROYED != 0 {
            window_fire_pane_prompt(c"pane-prompt-closed", owner, type_0);
        }
    }
}

fn window_pane_has_prompt(wp: &window_pane) -> ::core::ffi::c_int {
    wp.prompt.is_some() as ::core::ffi::c_int
}

fn window_pane_update_prompt(
    pane_owner: &Rc<std::cell::RefCell<window_pane>>,
    msg: &CStr,
    input: Option<&CStr>,
) {
    // Updating expands formats, which may read the pane.
    let prompt = pane_owner
        .borrow()
        .prompt
        .as_ref()
        .map(|prompt| prompt.downgrade());
    if let Some(prompt) = prompt {
        prompt_update(
            &mut prompt.try_borrow_mut().expect("unborrowed prompt"),
            msg,
            input,
        );
        pane_owner.borrow_mut().flags |= PANE_REDRAW;
    }
}

fn window_pane_prompt_key(
    pane_owner: &Rc<std::cell::RefCell<window_pane>>,
    client_owner: Option<&ClientRef>,
    mut key: key_code,
    m: Option<&mut mouse_event>,
) -> prompt_key_result {
    let (prompt, wpp, wp_id) = {
        let wp = pane_owner.borrow();
        (
            wp.prompt.as_ref().map(|prompt| prompt.downgrade()),
            wp.prompt_data.clone(),
            wp.id,
        )
    };
    let mut result: prompt_key_result = PROMPT_KEY_NOT_HANDLED;
    let mut x: u_int = 0;
    let mut y: u_int = 0;
    let mut py: u_int = 0;
    let mut redraw: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    let Some(prompt) = prompt else {
        return PROMPT_KEY_NOT_HANDLED;
    };
    if !wpp.is_empty() {
        wpp.try_borrow_mut().expect("live prompt callback record").c =
            client_owner.map(Rc::downgrade).unwrap_or_default();
    }
    if key as ::core::ffi::c_ulonglong & KEYC_MASK_KEY
        == KEYC_MOUSE as ::core::ffi::c_ulong as ::core::ffi::c_ulonglong
        || key as ::core::ffi::c_ulonglong & KEYC_MASK_TYPE
            >= (KEYC_TYPE_MOUSEMOVE as ::core::ffi::c_int as ::core::ffi::c_ulonglong)
                << 32 as ::core::ffi::c_int
            && key as ::core::ffi::c_ulonglong & KEYC_MASK_TYPE
                <= (KEYC_TYPE_TRIPLECLICK as ::core::ffi::c_int as ::core::ffi::c_ulonglong)
                    << 32 as ::core::ffi::c_int
    {
        if m.is_none_or(|m| {
            m.b & MOUSE_MASK_BUTTONS as u_int != MOUSE_BUTTON_1 as u_int
                || m.b & MOUSE_MASK_DRAG as u_int != 0
                || m.b & MOUSE_MASK_BUTTONS as u_int == 3 as u_int
                || mouse_at(pane_owner, m, &mut x, &mut y, 0 as ::core::ffi::c_int)
                    != 0 as ::core::ffi::c_int
        }) {
            result = PROMPT_KEY_NOT_HANDLED;
        } else {
            if client_owner.is_some_and(|owner| status_at_line(owner) == 0) {
                py = 0 as u_int;
            } else {
                py = pane_owner.borrow().sy.wrapping_sub(1 as u_int);
            }
            if y == py {
                let sx = pane_owner.borrow().sx;
                result = prompt_mouse(
                    &mut prompt.try_borrow_mut().expect("live unborrowed prompt"),
                    x,
                    0 as u_int,
                    sx,
                    Some(&mut redraw),
                );
            } else {
                result = PROMPT_KEY_NOT_HANDLED;
            }
        }
    } else {
        result = prompt_key(&prompt, key, &mut redraw);
    }
    let Some(lookup_wp_owner) = window_pane_find_by_id(wp_id) else {
        return result;
    };
    let current = |owner: &Rc<std::cell::RefCell<window_pane>>| {
        owner
            .borrow()
            .prompt
            .as_ref()
            .is_some_and(|current| prompt.is(current))
    };
    if !wpp.is_empty() && lookup_wp_owner.borrow().prompt_data == wpp {
        wpp.try_borrow_mut().expect("live prompt callback record").c = Weak::new();
    }
    if current(&lookup_wp_owner)
        && (result as ::core::ffi::c_uint
            == PROMPT_KEY_CLOSE as ::core::ffi::c_int as ::core::ffi::c_uint
            || prompt_closed(&prompt.try_borrow_mut().expect("live unborrowed prompt")) != 0)
    {
        window_pane_clear_prompt(&lookup_wp_owner);
    }
    if redraw != 0 || !current(&lookup_wp_owner) {
        lookup_wp_owner.borrow_mut().flags |= PANE_REDRAW;
    }
    result
}

fn window_pane_copy_paste(owner: &std::rc::Rc<std::cell::RefCell<window_pane>>, bytes: &[u8]) {
    let window_owner = owner.window_observer().upgrade().expect("pane window");
    for pane_owner in window_owner
        .pane_snapshot()
        .iter()
        .filter_map(std::rc::Weak::upgrade)
    {
        if Rc::ptr_eq(&pane_owner, owner) {
            continue;
        }
        let accepts_input = {
            let loop_0 = pane_owner.borrow();
            loop_0.modes.is_empty() && loop_0.fd.is_some() && !loop_0.flags & PANE_INPUTOFF != 0
        };
        if accepts_input
            && pane_owner.is_visible()
            && options_get_number(&pane_owner.borrow_options_mut(), c"synchronize-panes") != 0
        {
            log_debug(format_args!(
                "{}: {}",
                "window_pane_copy_paste",
                log_cstr_n(bytes)
            ));
            let event = pane_owner.borrow().event.clone();
            let _ = event.with_stream(|event| {
                bufferevent_write(event, bytes);
            });
        }
    }
    drop(window_owner);
}

fn window_pane_copy_key(owner: &std::rc::Rc<std::cell::RefCell<window_pane>>, key: key_code) {
    let window_owner = owner.window_observer().upgrade().expect("pane window");
    for pane_owner in window_owner
        .pane_snapshot()
        .iter()
        .filter_map(std::rc::Weak::upgrade)
    {
        if Rc::ptr_eq(&pane_owner, owner) {
            continue;
        }
        let accepts_input = {
            let loop_0 = pane_owner.borrow();
            loop_0.modes.is_empty() && loop_0.fd.is_some() && !loop_0.flags & PANE_INPUTOFF != 0
        };
        if accepts_input
            && pane_owner.is_visible()
            && options_get_number(&pane_owner.borrow_options_mut(), c"synchronize-panes") != 0
        {
            input_key_pane(&pane_owner, key, None);
        }
    }
    drop(window_owner);
}

fn window_pane_paste(
    pane_owner: &std::rc::Rc<std::cell::RefCell<window_pane>>,
    mut key: key_code,
    bytes: &[u8],
) {
    {
        let wp = pane_owner.borrow();
        if !wp.modes.is_empty() {
            return;
        }
        if wp.fd.is_none() || wp.flags & PANE_INPUTOFF != 0 {
            return;
        }
    }
    if key as ::core::ffi::c_ulonglong & KEYC_MASK_TYPE
        == (KEYC_TYPE_FUNCTION as ::core::ffi::c_int as ::core::ffi::c_ulonglong)
            << 32 as ::core::ffi::c_int
        && (key as ::core::ffi::c_ulonglong & KEYC_MASK_KEY
            == KEYC_PASTE_START as ::core::ffi::c_ulong as ::core::ffi::c_ulonglong
            || key as ::core::ffi::c_ulonglong & KEYC_MASK_KEY
                == KEYC_PASTE_END as ::core::ffi::c_ulong as ::core::ffi::c_ulonglong)
        && !pane_owner
            .screen_mode(true)
            .expect("displayed pane screen")
            .mode
            & MODE_BRACKETPASTE
            != 0
    {
        return;
    }
    log_debug(format_args!(
        "{}: {}",
        "window_pane_paste",
        log_cstr_n(bytes)
    ));
    let event = pane_owner.borrow().event.clone();
    let _ = event.with_stream(|event| {
        bufferevent_write(event, bytes);
    });
    if options_get_number(&pane_owner.borrow_options_mut(), c"synchronize-panes") != 0 {
        window_pane_copy_paste(pane_owner, bytes);
    }
}

fn window_pane_key(
    pane_owner: &std::rc::Rc<std::cell::RefCell<window_pane>>,
    client_owner: Option<&ClientRef>,
    mut wl: refbox::Weak<winlink>,
    mut key: key_code,
    m: Option<&mut mouse_event>,
) -> ::core::ffi::c_int {
    let mut wme: refbox::Weak<window_mode_entry> = refbox::Weak::new();
    if (key as ::core::ffi::c_ulonglong & KEYC_MASK_KEY
        == KEYC_MOUSE as ::core::ffi::c_ulong as ::core::ffi::c_ulonglong
        || key as ::core::ffi::c_ulonglong & KEYC_MASK_TYPE
            >= (KEYC_TYPE_MOUSEMOVE as ::core::ffi::c_int as ::core::ffi::c_ulonglong)
                << 32 as ::core::ffi::c_int
            && key as ::core::ffi::c_ulonglong & KEYC_MASK_TYPE
                <= (KEYC_TYPE_TRIPLECLICK as ::core::ffi::c_int as ::core::ffi::c_ulonglong)
                    << 32 as ::core::ffi::c_int)
        && m.is_none()
    {
        return -(1 as ::core::ffi::c_int);
    }
    wme = pane_owner.borrow().active_mode_entry();
    if wme.is_alive() {
        if key as ::core::ffi::c_ulonglong & KEYC_MASK_TYPE
            == (KEYC_TYPE_MOUSEMOVE as ::core::ffi::c_int as ::core::ffi::c_ulonglong)
                << 32 as ::core::ffi::c_int
        {
            return 0 as ::core::ffi::c_int;
        }
        let callback = wme.try_borrow().expect("live mode entry").mode.key;
        if let (Some(callback), Some(client)) = (callback, client_owner) {
            key &= !KEYC_MASK_FLAGS;
            callback(wme, client, wl, key, m);
        }
        return 0 as ::core::ffi::c_int;
    }
    {
        let wp = pane_owner.borrow();
        if wp.fd.is_none() || wp.flags & PANE_INPUTOFF != 0 {
            return 0 as ::core::ffi::c_int;
        }
    }
    if input_key_pane(pane_owner, key, m.as_deref()) != 0 as ::core::ffi::c_int {
        return -(1 as ::core::ffi::c_int);
    }
    if key as ::core::ffi::c_ulonglong & KEYC_MASK_KEY
        == KEYC_MOUSE as ::core::ffi::c_ulong as ::core::ffi::c_ulonglong
        || key as ::core::ffi::c_ulonglong & KEYC_MASK_TYPE
            >= (KEYC_TYPE_MOUSEMOVE as ::core::ffi::c_int as ::core::ffi::c_ulonglong)
                << 32 as ::core::ffi::c_int
            && key as ::core::ffi::c_ulonglong & KEYC_MASK_TYPE
                <= (KEYC_TYPE_TRIPLECLICK as ::core::ffi::c_int as ::core::ffi::c_ulonglong)
                    << 32 as ::core::ffi::c_int
    {
        return 0 as ::core::ffi::c_int;
    }
    if options_get_number(&pane_owner.borrow_options_mut(), c"synchronize-panes") != 0 {
        window_pane_copy_key(pane_owner, key);
    }
    0 as ::core::ffi::c_int
}

fn window_pane_exited(wp: &window_pane) -> ::core::ffi::c_int {
    (wp.fd.is_none() || wp.flags & PANE_EXITED != 0) as ::core::ffi::c_int
}

fn window_pane_search(
    wp: &window_pane,
    term: &CStr,
    mut regex: ::core::ffi::c_int,
    mut ignore: ::core::ffi::c_int,
) -> u_int {
    let grid = wp.base.grid();
    let mut regex_storage = RegexStorage::default();
    let mut i: u_int = 0;
    let mut flags: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    let mut found: ::core::ffi::c_int = 0;
    let glob = if regex == 0 {
        if ignore != 0 {
            flags |= FNM_CASEFOLD;
        }
        let term = term.to_bytes();
        let mut pattern = Vec::with_capacity(term.len() + 2);
        pattern.push(b'*');
        pattern.extend_from_slice(term);
        pattern.push(b'*');
        Some(CString::new(pattern).expect("search term contains no NUL"))
    } else {
        if ignore != 0 {
            flags |= REG_ICASE;
        }
        None
    };
    let regex_owner = if regex != 0 {
        let Ok(regex) = regex_storage.compile(term, flags | REG_EXTENDED) else {
            return 0;
        };
        Some(regex)
    } else {
        None
    };
    i = 0 as u_int;
    while i < grid.sy {
        let mut line = grid_view_string_cells_bytes(grid, i, grid.sx);
        if let Some(nul) = line.iter().position(|&byte| byte == 0) {
            line.truncate(nul);
        }
        while let Some(&last) = line.last() {
            if !matches!(last, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
                break;
            }
            line.pop();
        }
        line.push(0);
        log_debug(format_args!(
            "{}: {}",
            "window_pane_search",
            log_bytes(&line)
        ));
        if regex == 0 {
            found = fnmatch(
                glob.as_ref().expect("nonregex search has a pattern"),
                CStr::from_bytes_with_nul(&line).expect("line truncated at its first NUL"),
                flags,
            ) as ::core::ffi::c_int;
        } else {
            found = regex_owner
                .as_ref()
                .unwrap()
                .is_match(CStr::from_bytes_with_nul(&line).unwrap()) as i32;
        }
        if found != 0 {
            break;
        }
        i = i.wrapping_add(1);
    }
    drop(regex_owner);
    if i == grid.sy {
        return 0 as u_int;
    }
    i.wrapping_add(1 as u_int)
}

fn window_pane_full_size_offset(
    pane_owner: &Rc<std::cell::RefCell<window_pane>>,
) -> (::core::ffi::c_int, ::core::ffi::c_int, u_int, u_int) {
    let wp = pane_owner.borrow();
    let sb_w = if window_pane_scrollbar_reserve(&wp) != 0 {
        (wp.scrollbar_style.width + wp.scrollbar_style.pad) as u_int
    } else {
        0
    };
    let xoff = if wp
        .window_handle()
        .expect("pane parent")
        .scrollbar_position()
        == PANE_SCROLLBARS_LEFT
    {
        (wp.xoff as u_int).wrapping_sub(sb_w) as ::core::ffi::c_int
    } else {
        wp.xoff
    };
    (xoff, wp.yoff, wp.sx.wrapping_add(sb_w), wp.sy)
}

fn window_pane_input_callback(cdata: &window_pane_input_data, buffer: &mut SegmentedBuf) {
    let client = cdata.client.as_ref().expect("pane input client");
    let len = buffer.len();
    let lookup_wp_owner = window_pane_find_by_id(cdata.wp);
    let file = cdata.file.upgrade();
    if let Some(cancelled) = file
        .as_ref()
        .filter(|_| lookup_wp_owner.is_none() || client.is_dead())
    {
        if lookup_wp_owner.is_none() {
            client.request_exit(1);
        }
        file_cancel(&mut cancelled.borrow_mut());
    } else {
        let bytes = buffer.make_contiguous();
        input_parse_buffer(lookup_wp_owner.as_ref().expect("live pane"), bytes);
    }
    buffer.advance(len.min(buffer.len()));
}

/// Finish the command once client stdin ends. A dead file client never
/// reports; input that ends after its pane is gone exits the client with 1 and
/// never resumes (tmux's window_pane_input_callback).
async fn window_pane_input_complete(
    wait: impl std::future::Future<Output = Option<FileOutcome>>,
    file: Weak<std::cell::RefCell<client_file>>,
    client: crate::shared::client::ClientWeak,
    wp: u_int,
) {
    if wait.await.is_none() {
        return std::future::pending().await;
    }
    {
        if window_pane_find_by_id(wp).is_some() {
            return;
        }
        if let Some(client) = client.upgrade() {
            client.request_exit(1);
        }
        if let Some(file) = file.upgrade() {
            file_cancel(&mut file.borrow_mut());
        }
    }
    std::future::pending().await
}

fn window_pane_start_input(
    wp_owner: &Rc<std::cell::RefCell<window_pane>>,
    c_owner: Option<&ClientRef>,
) -> Result<Option<impl std::future::Future<Output = ()> + 'static>, std::ffi::CString> {
    let (flags, wp_id) = {
        let wp = wp_owner.borrow();
        (wp.flags, wp.id)
    };
    let c: Option<ClientRef> = c_owner.cloned();
    if flags & PANE_EMPTY == 0 {
        return Err(c"pane is not empty".to_owned());
    }
    if c.as_ref().expect("live client").flags() & (CLIENT_DEAD | CLIENT_EXITED) as uint64_t != 0 {
        return Ok(None);
    }
    if !c
        .as_ref()
        .expect("live client")
        .attached_session()
        .upgrade()
        .is_none()
    {
        return Ok(None);
    }
    let mut cdata = Box::new(window_pane_input_data {
        client: c.clone(),
        wp: wp_id,
        file: Weak::new(),
    });
    let mut input = Weak::new();
    let wait = file_read_wait(c_owner, c"-", |file| {
        input = file.clone();
        cdata.file = file;
        cdata.into_callback()
    });
    let client = c_owner.map_or_else(Weak::new, Rc::downgrade);
    Ok(Some(window_pane_input_complete(wait, input, client, wp_id)))
}

fn window_pane_update_used_data(
    wp_owner: &Rc<std::cell::RefCell<window_pane>>,
    offset: fn(&mut window_pane) -> &mut window_pane_offset,
    mut size: size_t,
) {
    let mut wp = wp_owner.borrow_mut();
    let used: size_t = offset(&mut wp).used.wrapping_sub(wp.base_offset);
    let Some(available) = wp.event.with_stream(|event| event.input.len()) else {
        return;
    };
    if size > available.saturating_sub(used) {
        size = available.saturating_sub(used);
    }
    let wpo = offset(&mut wp);
    wpo.used = wpo.used.wrapping_add(size);
}

fn window_pane_default_cursor(wp_owner: &Rc<std::cell::RefCell<window_pane>>) {
    let cursor = screen_get_default_cursor(&OptionsScope::Pane(Rc::downgrade(wp_owner)));
    wp_owner
        .borrow_mut()
        .with_screen_mut(|screen| screen_set_default_cursor(screen, cursor))
        .expect("displayed pane screen");
}

fn window_pane_mode(wp: &window_pane) -> ::core::ffi::c_int {
    if let Some(active) = wp.active_mode() {
        if std::ptr::eq(active, &window_copy_mode) {
            return 1 as ::core::ffi::c_int;
        }
        if std::ptr::eq(active, &window_view_mode) {
            return 2 as ::core::ffi::c_int;
        }
    }
    0 as ::core::ffi::c_int
}

fn window_pane_show_scrollbar(wp: &window_pane) -> ::core::ffi::c_int {
    if wp.base.saved_grid.is_some() {
        return 0;
    }
    let window = wp.window_handle().expect("live window");
    if window.zoomed_pane().strong_count() != 0
        && window.active_pane().upgrade().is_some_and(|active| {
            active
                .borrow()
                .active_mode()
                .is_some_and(|mode| mode.flags & WINDOW_MODE_HIDE_SCROLLBARS != 0)
        })
    {
        return 0;
    }
    let mode = window.scrollbar_mode();
    (mode == PANE_SCROLLBARS_ALWAYS
        || mode == PANE_SCROLLBARS_AUTOHIDE
        || mode == PANE_SCROLLBARS_MODAL && window_pane_mode(wp) != WINDOW_PANE_NO_MODE) as _
}

fn window_pane_scrollbar_reserve(wp: &window_pane) -> ::core::ffi::c_int {
    if window_pane_show_scrollbar(wp) == 0 {
        return 0 as ::core::ffi::c_int;
    }
    (((wp.window_handle().as_ref()).expect("live window")).scrollbar_mode()
        == PANE_SCROLLBARS_ALWAYS) as ::core::ffi::c_int
}

fn window_pane_scrollbar_overlay(wp: &window_pane) -> ::core::ffi::c_int {
    if window_pane_show_scrollbar(wp) == 0 {
        return 0 as ::core::ffi::c_int;
    }
    window_pane_scrollbar_auto_hide(wp)
}

fn window_pane_scrollbar_visible(wp: &window_pane) -> ::core::ffi::c_int {
    if window_pane_show_scrollbar(wp) == 0 {
        return 0 as ::core::ffi::c_int;
    }
    if window_pane_scrollbar_auto_hide(wp) == 0 {
        return 1 as ::core::ffi::c_int;
    }
    wp.sb_auto_visible
}

fn window_pane_scrollbar_start_timer(pane_owner: &Rc<std::cell::RefCell<window_pane>>) {
    let mut delay: u_int = 0;
    let window = {
        let wp = pane_owner.borrow();
        if window_pane_scrollbar_auto_hide(&wp) == 0 || wp.sb_auto_visible == 0 {
            return;
        }
        wp.window_handle().expect("live window")
    };
    delay = options_get_number(&window.borrow_options_mut(), c"pane-scrollbars-timeout") as u_int;
    drop(window);
    let timeout = Duration::from_millis(delay as u64);
    let old = pane_owner.borrow_mut().sb_auto_timer.take();
    drop(old);
    let observer = std::rc::Rc::downgrade(pane_owner);
    let timer = Timer::new(timeout, move || {
        if let Some(owner) = observer.upgrade() {
            window_pane_scrollbar_timer(&owner);
        }
    })
    .expect("arm timer");
    pane_owner.borrow_mut().sb_auto_timer = Some(timer);
}

fn window_pane_scrollbar_show(pane_owner: &Rc<std::cell::RefCell<window_pane>>) {
    let mut changed: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    {
        let wp = pane_owner.borrow();
        if window_pane_scrollbar_auto_hide(&wp) == 0 {
            return;
        }
        if window_pane_show_scrollbar(&wp) == 0 {
            return;
        }
    }
    let old = {
        let mut wp = pane_owner.borrow_mut();
        if wp.sb_auto_visible == 0 {
            wp.sb_auto_visible = 1 as ::core::ffi::c_int;
            changed = 1 as ::core::ffi::c_int;
        }
        wp.sb_auto_timer.take()
    };
    drop(old);

    window_pane_scrollbar_start_timer(pane_owner);

    if changed != 0 {
        window_pane_scrollbar_redraw_visibility(pane_owner);
    }
}

fn window_pane_scrollbar_hide(pane_owner: &Rc<std::cell::RefCell<window_pane>>) {
    let old = pane_owner.borrow_mut().sb_auto_timer.take();
    drop(old);
    {
        let mut wp = pane_owner.borrow_mut();
        if wp.sb_auto_visible == 0 {
            return;
        }
        wp.sb_auto_visible = 0 as ::core::ffi::c_int;
    }
    window_pane_scrollbar_redraw_visibility(pane_owner);
}

fn window_pane_get_bg(wp_owner: &Rc<std::cell::RefCell<window_pane>>) -> ::core::ffi::c_int {
    let mut c: ::core::ffi::c_int = 0;
    let mut defaults: grid_cell = grid_cell {
        data: utf8_data {
            data: [0; 32],
            have: 0,
            size: 0,
            width: 0,
        },
        attr: 0,
        flags: 0,
        fg: 0,
        bg: 0,
        us: 0,
        link: 0,
    };
    c = window_pane_get_bg_control_client(wp_owner);
    if c == -(1 as ::core::ffi::c_int) {
        defaults = wp_owner.default_colours().0;
        if defaults.bg == 8 as ::core::ffi::c_int || defaults.bg == 9 as ::core::ffi::c_int {
            c = window_get_bg_client(wp_owner);
        } else {
            c = defaults.bg;
        }
    }
    c
}

fn window_get_bg_client(wp_owner: &Rc<std::cell::RefCell<window_pane>>) -> ::core::ffi::c_int {
    let window = wp_owner.borrow().window.clone();
    let mut loop_0: Option<ClientRef> = None;
    let mut registry_loop_0_owner = ClientRegistry::first();
    loop_0 = registry_loop_0_owner.clone();
    while !loop_0.is_none() {
        if !(loop_0.as_ref().expect("live client").flags() & CLIENT_UNATTACHEDFLAGS as uint64_t
            != 0)
            && !(loop_0
                .as_ref()
                .expect("live client")
                .attached_session()
                .upgrade()
                .is_none()
                || (loop_0
                    .as_ref()
                    .expect("live client")
                    .attached_session()
                    .upgrade()
                    .expect("live session")
                    .contains_window(&window.upgrade().expect("live window"))
                    as i32)
                    == 0)
            && !(loop_0
                .as_ref()
                .expect("live client")
                .borrow_terminal()
                .reported_colours()
                .1
                == -(1 as ::core::ffi::c_int))
        {
            return loop_0
                .as_ref()
                .expect("live client")
                .borrow_terminal()
                .reported_colours()
                .1;
        }
        registry_loop_0_owner = ClientRegistry::next(
            registry_loop_0_owner
                .as_ref()
                .expect("current registry client"),
        );
        loop_0 = registry_loop_0_owner.clone();
    }
    -(1 as ::core::ffi::c_int)
}

fn window_pane_get_bg_control_client(
    pane: &Rc<std::cell::RefCell<window_pane>>,
) -> ::core::ffi::c_int {
    let colour = pane.borrow().control_bg;
    if colour == -1 {
        return -1;
    }
    let mut cursor = ClientRegistry::first();
    while let Some(client) = cursor {
        if client.is_control() {
            return colour;
        }
        cursor = ClientRegistry::next(&client);
    }
    -1
}

fn window_pane_get_fg(wp_owner: &Rc<std::cell::RefCell<window_pane>>) -> ::core::ffi::c_int {
    let window = wp_owner.borrow().window.clone();
    let mut loop_0: Option<ClientRef> = None;
    let mut registry_loop_0_owner = ClientRegistry::first();
    loop_0 = registry_loop_0_owner.clone();
    while !loop_0.is_none() {
        if !(loop_0.as_ref().expect("live client").flags() & CLIENT_UNATTACHEDFLAGS as uint64_t
            != 0)
            && !(loop_0
                .as_ref()
                .expect("live client")
                .attached_session()
                .upgrade()
                .is_none()
                || (loop_0
                    .as_ref()
                    .expect("live client")
                    .attached_session()
                    .upgrade()
                    .expect("live session")
                    .contains_window(&window.upgrade().expect("live window"))
                    as i32)
                    == 0)
            && !(loop_0
                .as_ref()
                .expect("live client")
                .borrow_terminal()
                .reported_colours()
                .0
                == -(1 as ::core::ffi::c_int))
        {
            return loop_0
                .as_ref()
                .expect("live client")
                .borrow_terminal()
                .reported_colours()
                .0;
        }
        registry_loop_0_owner = ClientRegistry::next(
            registry_loop_0_owner
                .as_ref()
                .expect("current registry client"),
        );
        loop_0 = registry_loop_0_owner.clone();
    }
    -(1 as ::core::ffi::c_int)
}

fn window_pane_get_fg_control_client(
    pane: &Rc<std::cell::RefCell<window_pane>>,
) -> ::core::ffi::c_int {
    let colour = pane.borrow().control_fg;
    if colour == -1 {
        return -1;
    }
    let mut cursor = ClientRegistry::first();
    while let Some(client) = cursor {
        if client.is_control() {
            return colour;
        }
        cursor = ClientRegistry::next(&client);
    }
    -1
}

fn window_pane_get_theme(wp_owner: Option<&Rc<std::cell::RefCell<window_pane>>>) -> client_theme {
    let mut loop_0: Option<ClientRef> = None;
    let mut found_light: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    let mut found_dark: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    let Some(pane) = wp_owner else {
        return THEME_UNKNOWN;
    };
    let window = pane.borrow().window_handle().expect("live window");
    let mut registry_loop_0_owner = ClientRegistry::first();
    loop_0 = registry_loop_0_owner.clone();
    while !loop_0.is_none() {
        if !(loop_0.as_ref().expect("live client").flags() & CLIENT_UNATTACHEDFLAGS as uint64_t
            != 0)
            && !(loop_0
                .as_ref()
                .expect("live client")
                .attached_session()
                .upgrade()
                .is_none()
                || (loop_0
                    .as_ref()
                    .expect("live client")
                    .attached_session()
                    .upgrade()
                    .expect("live session")
                    .contains_window(&window) as i32)
                    == 0)
        {
            match loop_0.as_ref().expect("live client").terminal_theme() as ::core::ffi::c_uint {
                1 => {
                    found_light = 1 as ::core::ffi::c_int;
                }
                2 => {
                    found_dark = 1 as ::core::ffi::c_int;
                }
                _ => {}
            }
        }
        registry_loop_0_owner = ClientRegistry::next(
            registry_loop_0_owner
                .as_ref()
                .expect("current registry client"),
        );
        loop_0 = registry_loop_0_owner.clone();
    }
    drop(window);
    if found_dark != 0 && found_light == 0 {
        return THEME_DARK;
    }
    if found_light != 0 && found_dark == 0 {
        return THEME_LIGHT;
    }
    colour_totheme(window_pane_get_bg(pane))
}

fn window_pane_send_theme_update(pane_owner: &Rc<std::cell::RefCell<window_pane>>) {
    let mut theme: client_theme = THEME_UNKNOWN;
    {
        let wp = pane_owner.borrow();
        if window_pane_exited(&wp) != 0 {
            return;
        }
        if !wp.flags & PANE_THEMECHANGED != 0 {
            return;
        }
    }
    if !pane_owner
        .screen_mode(true)
        .expect("displayed pane screen")
        .mode
        & MODE_THEME_UPDATES
        != 0
    {
        return;
    }
    theme = window_pane_get_theme(Some(pane_owner));
    let (id, event) = {
        let mut wp = pane_owner.borrow_mut();
        if theme as ::core::ffi::c_uint == wp.last_theme as ::core::ffi::c_uint {
            return;
        }
        wp.last_theme = theme;
        wp.flags &= !PANE_THEMECHANGED;
        (wp.id, wp.event.clone())
    };
    match theme as ::core::ffi::c_uint {
        1 => {
            log_debug(format_args!(
                "{}: %{} light theme",
                "window_pane_send_theme_update",
                { id }
            ));
            let _ = event.with_stream(|event| bufferevent_write(event, b"\x1B[?997;2n"));
        }
        2 => {
            log_debug(format_args!(
                "{}: %{} dark theme",
                "window_pane_send_theme_update",
                { id }
            ));
            let _ = event.with_stream(|event| bufferevent_write(event, b"\x1B[?997;1n"));
        }
        0 => {
            log_debug(format_args!(
                "{}: %{} unknown theme",
                "window_pane_send_theme_update",
                { id }
            ));
        }
        _ => {}
    };
}

fn window_pane_status_get_range(
    pane_owner: &Rc<std::cell::RefCell<window_pane>>,
    x: u_int,
    y: u_int,
) -> Option<style_range> {
    let pane_status = window_pane_get_pane_status(pane_owner);
    let wp = pane_owner.borrow();
    let line = if pane_status == PANE_STATUS_TOP {
        (wp.yoff - 1) as u_int
    } else if pane_status == PANE_STATUS_BOTTOM {
        (wp.yoff as u_int).wrapping_add(wp.sy)
    } else {
        0
    };
    if pane_status == PANE_STATUS_OFF || line != y {
        return None;
    }
    let x = x.wrapping_sub(wp.xoff as u_int).wrapping_sub(2);
    wp.border_status_line
        .ranges
        .iter()
        .find(|range| x >= range.start && x < range.end)
        .map(|range| **range)
}

fn window_pane_get_pane_status(
    pane_owner: &Rc<std::cell::RefCell<window_pane>>,
) -> ::core::ffi::c_int {
    let (window, hides_status) = {
        let wp = pane_owner.borrow();
        (
            wp.window_handle().expect("pane window"),
            wp.active_mode()
                .is_some_and(|mode| mode.flags & WINDOW_MODE_HIDE_PANE_STATUS != 0),
        )
    };
    if hides_status && std::ptr::eq(window.zoomed_pane().as_ptr(), Rc::as_ptr(pane_owner)) {
        return PANE_STATUS_OFF;
    }
    if pane_owner.is_floating() && !window.zoomed_pane().ptr_eq(&Rc::downgrade(pane_owner)) {
        if pane_owner.pane_lines() == PANE_LINES_NONE {
            return PANE_STATUS_OFF;
        }
        return match options_get_number(&pane_owner.borrow_options_mut(), c"pane-border-status")
            as i32
        {
            crate::shared::pane::PANE_STATUS_TOP_FLOATING => PANE_STATUS_TOP,
            crate::shared::pane::PANE_STATUS_BOTTOM_FLOATING => PANE_STATUS_BOTTOM,
            status => status,
        };
    }
    window.pane_border_status()
}

fn window_pane_get_pane_lines(wp: &window_pane) -> pane_lines {
    let window = wp.window_handle().expect("pane window");
    let zoomed = window
        .zoomed_pane()
        .upgrade()
        .is_some_and(|pane| pane.id() == wp.id);
    if !zoomed
        && wp
            .layout_meta
            .as_deref()
            .is_some_and(|meta| meta.is::<crate::window::FloatingPane>())
    {
        return options_get_number(
            wp.options.as_ref().expect("pane options"),
            c"pane-border-lines",
        ) as pane_lines;
    }
    window.pane_border_lines()
}

impl Drop for window_pane {
    fn drop(&mut self) {
        log_debug(format_args!("pane %{} freed", { self.id }));
        drop(self.ictx.take());
    }
}

pub(crate) use input::{input_cancel_observed_requests, input_reply_observed_requests};
pub use input::{
    input_init, input_parse_screen, input_pending, input_request_reply, input_set_buffer_size,
    InputRequestReply,
};

#[cfg(test)]
mod pane_prompt_data_tests {
    use crate::shared::prompt::PROMPT_SINGLE;
    use crate::shared::prompt::PROMPT_TYPE_COMMAND;
    use crate::shared::prompt::prompt;
    use super::{
        Weak, u_int, window_pane_prompt, window_pane_prompt_free_callback,
        window_pane_prompt_input_callback,
    };

    use crate::text::utf8::utf8_fromcstr_vec;

    fn data(wp_id: u_int) -> refbox::RefBox<crate::shared::pane::window_pane_prompt> {
        refbox::RefBox::new(window_pane_prompt {
            wp_id,
            c: Weak::new(),
            inputcb: None,
            freecb: None,
            type_0: PROMPT_TYPE_COMMAND,
        })
    }

    fn attach(
        data: refbox::RefBox<crate::shared::pane::window_pane_prompt>,
    ) -> refbox::RefBox<crate::shared::prompt::prompt> {
        let pr = refbox::RefBox::new(prompt {
            flags: PROMPT_SINGLE,
            buffer: utf8_fromcstr_vec(c""),
            ..Default::default()
        });
        let input = data.downgrade();
        pr.try_borrow_mut().unwrap().inputcb = Some(Box::new(move |text, key| {
            window_pane_prompt_input_callback(&input, text, key)
        }));
        let freed = data;
        pr.try_borrow_mut().unwrap().freecb =
            Some(Box::new(move || window_pane_prompt_free_callback(&freed)));
        pr
    }
}

#[cfg(feature = "test-support")]
pub mod wait_close_tests {
    use super::{
        pid_t, pty, window_pane, window_pane_tree, ClientRef, ExitStatusExt, Rc, Weak, WindowPane,
        PANE_EXITED, SIGHUP,
    };
    use crate::reactor::enqueue;
    use crate::server_client::queue_test_clients as clients;
    use crate::session::session_new_for_test;
    use std::cell::{Cell, RefCell};
    use std::io::Write;
    use std::process::ExitStatus;

    fn waiting_head(
        runtime: &mut crate::reactor::TestRuntime,
        owner: &ClientRef,
        pane: &Rc<RefCell<window_pane>>,
        ran: &Rc<Cell<bool>>,
    ) -> Weak<()> {
        let guard = Rc::new(());
        let head = Rc::downgrade(&guard);
        let wait = pane.wait_for(
            crate::shared::pane::PaneWaitFor::ProcessExit,
            Rc::downgrade(owner),
        );
        enqueue(Some(owner), async move {
            let _guard = guard;
            wait.await;
        });
        let ran = ran.clone();
        enqueue(Some(owner), async move {
            ran.set(true);
        });
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        head
    }

    fn draining_pane(pid: pid_t) -> Rc<RefCell<window_pane>> {
        let pane = window_pane::new();
        let (output, mut input) = std::io::pipe().unwrap();
        input.write_all(b"x").unwrap();
        {
            let mut state = pane.borrow_mut();
            state.fd = Some(pty::PanePty::new(output.into()));
            state.pid = pid;
        }
        window_pane_tree::insert(Rc::clone(&pane));
        pane
    }

    fn reap(
        runtime: &mut crate::reactor::TestRuntime,
        owner: &ClientRef,
        pid: pid_t,
        status: i32,
    ) -> i32 {
        let ran = Rc::new(Cell::new(false));
        let pane = draining_pane(pid);
        let head = waiting_head(runtime, owner, &pane, &ran);
        assert!(pane.process_exited(pid, ExitStatus::from_raw(status)));
        assert!(pane.borrow().wait_close.is_none());
        let retval = clients::return_value(owner);
        assert!(!ran.get());
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(head.upgrade().is_none());
        assert!(ran.get());
        pane.destroy();
        retval
    }

    pub fn process_exit_reports_its_status_to_a_sessionless_waiter_and_resumes_it() {
        let mut runtime = crate::reactor::TestRuntime::new().unwrap();
        let owner = clients::with_queue();
        assert_eq!(reap(&mut runtime, &owner, 4242, 5 << 8), 5);
        assert_eq!(
            reap(&mut runtime, &owner, 4243, libc::SIGTERM),
            128 + libc::SIGTERM
        );
        let session = session_new_for_test();
        clients::attach(&owner, Some(&session));
        assert_eq!(
            reap(&mut runtime, &owner, 4244, 7 << 8),
            128 + libc::SIGTERM
        );
        clients::attach(&owner, None);
    }

    pub fn destroying_a_waited_pane_before_its_exit_reports_sighup() {
        let mut runtime = crate::reactor::TestRuntime::new().unwrap();
        let owner = clients::with_queue();
        let ran = Rc::new(Cell::new(false));
        let pane = draining_pane(4245);
        let head = waiting_head(&mut runtime, &owner, &pane, &ran);
        pane.destroy();
        assert_eq!(clients::return_value(&owner), 128 + SIGHUP);
        assert!(!ran.get());
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(head.upgrade().is_none());
        assert!(ran.get());
    }

    pub fn a_cancelled_waiter_keeps_an_exited_pane_until_its_status_is_ready() {
        let mut runtime = crate::reactor::TestRuntime::new().unwrap();
        let owner = clients::with_queue();
        let ran = Rc::new(Cell::new(false));
        let pane = window_pane::new();
        {
            let mut state = pane.borrow_mut();
            state.fd = None;
            state.flags |= PANE_EXITED;
        }
        window_pane_tree::insert(Rc::clone(&pane));
        assert!(pane.destroy_ready());
        let head = waiting_head(&mut runtime, &owner, &pane, &ran);
        assert!(!pane.destroy_ready());
        let client = Rc::downgrade(&owner);
        drop(owner);
        assert!(client.upgrade().is_none());
        assert!(head.upgrade().is_none());
        assert!(pane
            .borrow()
            .wait_close
            .as_ref()
            .is_some_and(|(_, waiter)| waiter.is_cancelled()));
        assert!(!pane.destroy_ready());
        pane.borrow_mut().exit_status = Some(ExitStatus::from_raw(0));
        assert!(pane.destroy_ready());
        pane.destroy();
        assert!(!ran.get());
    }
}

#[cfg(feature = "test-support")]
pub mod input_wait_tests {
    use super::{
        u_int, uint64_t, window_pane, window_pane_input_complete, window_pane_tree, Client,
        ClientRef, FileOutcome, Rc, Weak, WindowPane,
    };
    use crate::reactor::enqueue;
    use crate::server_client::queue_test_clients as clients;

    fn append_input(
        runtime: &mut crate::reactor::TestRuntime,
        owner: &ClientRef,
        done: tiri_rt::oneshot::Receiver<FileOutcome>,
        wp: u_int,
    ) -> Weak<()> {
        let client = Rc::downgrade(owner);
        let guard = Rc::new(());
        let head = Rc::downgrade(&guard);
        enqueue(Some(owner), async move {
            let _guard = guard;
            window_pane_input_complete(done, Weak::new(), client, wp).await;
        });
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        head
    }

    fn eof() -> FileOutcome {
        FileOutcome {
            path: Some(c"-".to_owned()),
            error: 0,
            buffer: Default::default(),
        }
    }

    fn exiting(owner: &ClientRef) -> bool {
        owner.flags() & crate::shared::client::CLIENT_EXIT as uint64_t != 0
    }

    pub fn input_ending_with_its_pane_resumes_the_command() {
        let mut runtime = crate::reactor::TestRuntime::new().unwrap();
        let owner = clients::with_queue();
        let pane = window_pane::new();
        window_pane_tree::insert(Rc::clone(&pane));
        let (tx, rx) = tiri_rt::oneshot::channel();
        let head = append_input(&mut runtime, &owner, rx, pane.borrow().id);
        assert!(tx.send(eof()).is_ok());
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(head.upgrade().is_none());
        assert!(!exiting(&owner));
        pane.destroy();
    }

    pub fn input_ending_after_its_pane_is_gone_exits_the_client_and_parks() {
        let mut runtime = crate::reactor::TestRuntime::new().unwrap();
        let owner = clients::with_queue();
        let pane = window_pane::new();
        window_pane_tree::insert(Rc::clone(&pane));
        let (tx, rx) = tiri_rt::oneshot::channel();
        let head = append_input(&mut runtime, &owner, rx, pane.borrow().id);
        pane.destroy();
        assert!(tx.send(eof()).is_ok());
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(exiting(&owner));
        assert_eq!(clients::return_value(&owner), 1);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(head.upgrade().is_some(), "nothing after the input runs");
    }

    pub fn a_dead_file_client_parks_without_exiting() {
        let mut runtime = crate::reactor::TestRuntime::new().unwrap();
        let owner = clients::with_queue();
        let (tx, rx) = tiri_rt::oneshot::channel();
        let head = append_input(&mut runtime, &owner, rx, u_int::MAX);
        drop(tx);
        assert!(!exiting(&owner));
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert!(head.upgrade().is_some());
        drop(owner);
        assert!(head.upgrade().is_none());
    }
}
