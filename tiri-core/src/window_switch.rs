use crate::actions::sources::{capitalize_error, compile};
use crate::actions::{mouse_at, replace_template, Context};
use crate::arguments::{args, args_count, args_get, args_has, args_string};
use crate::format::bytes::write_cstr;
use crate::format::{format_create, format_defaults, format_expand_cstring};
use crate::format_draw::format_draw;
use crate::fuzzy::fuzzy_match_owned;
use crate::grid::{grid_default_cell, grid_get_cell};
use crate::options::OptionsScope;
use crate::prompt::{
    prompt_create, prompt_draw, prompt_incremental_start, prompt_key, prompt_mouse,
    prompt_set_options, prompt_update,
};
use crate::reactor::enqueue;
use crate::screen::{screen_init, screen_resize};
use crate::screen_write::{
    screen_write_cell, screen_write_clearendofline, screen_write_clearscreen,
    screen_write_cursormove, screen_write_start, screen_write_stop,
};
use crate::session::Session;
use std::rc::Rc;

use crate::actions::Target;
use crate::shared::abi::{bitstr_t, u_char, u_int};
use crate::shared::client::ClientRef;
use crate::shared::format::format_tree;
use crate::shared::format::FORMAT_NONE;
use crate::shared::grid::{grid_cell, utf8_data};
use crate::shared::key::{
    KEYC_DOUBLECLICK1_PANE, KEYC_DOWN, KEYC_MASK_KEY, KEYC_MASK_TYPE, KEYC_MOUSE,
    KEYC_TYPE_MOUSEMOVE, KEYC_TYPE_TRIPLECLICK, KEYC_UP, key_code,
};
use crate::shared::mouse::{mouse_event, MOUSE_BUTTON_1, MOUSE_MASK_BUTTONS, MOUSE_MASK_DRAG};
use crate::shared::prompt::{
    PROMPT_CLOSE, PROMPT_KEY_HANDLED, PROMPT_KEY_NOT_HANDLED, PROMPT_TYPE_SEARCH, prompt_key_result,
};
use crate::shared::prompt::{prompt_create_data, prompt_draw_data};
use crate::shared::prompt::{
    prompt_result, PROMPT_CONTINUE, PROMPT_EDITARROWS, PROMPT_INCREMENTAL, PROMPT_ISMODE,
    PROMPT_NOFORMAT,
};
use crate::shared::screen::{screen, MODE_CURSOR};
use crate::shared::session::SessionRef;
use crate::shared::sort::sort_criteria;
use crate::shared::sort::{SORT_ACTIVITY, SORT_NAME};

use crate::shared::window::{window_mode, window_mode_entry, winlink, ModeDataRef};
use crate::sort::{sort_get_sessions, sort_get_winlinks};
use crate::status::status_message_set;
use crate::style::style_apply_with_options;
use crate::winlink::winlink_find_by_index;
use crate::window_pane::WindowPane as _;
use std::ffi::{CStr, CString};

#[repr(C)]
pub(crate) struct window_switch_modedata {
    pub screen: screen,
    pub format: CString,
    pub command: CString,
    pub type_0: window_switch_type,
    pub filter: CString,
    pub prompt: Option<refbox::RefBox<crate::shared::prompt::prompt>>,
    pub prompt_cx: u_int,
    item_list: Vec<window_switch_itemdata>,
    matches: Vec<usize>,
    pub current: u_int,
    pub offset: u_int,
}
#[repr(C)]
pub(crate) struct window_switch_itemdata {
    pub type_0: window_switch_type,
    pub session: ::core::ffi::c_int,
    pub winlink: ::core::ffi::c_int,
    pub text: CString,
    match_mask: Option<Vec<bitstr_t>>,
    pub score: u_int,
    pub order: u_int,
}

pub(crate) type window_switch_type = ::core::ffi::c_uint;
pub(crate) const WINDOW_SWITCH_TYPE_WINDOW: window_switch_type = 1;
pub(crate) const WINDOW_SWITCH_TYPE_SESSION: window_switch_type = 0;

pub(crate) const WINDOW_SWITCH_DEFAULT_COMMAND: &std::ffi::CStr = c"switch-client -t '%%'";
pub(crate) const WINDOW_SWITCH_DEFAULT_FORMAT: &CStr = c"#{?window_format,#{window_name} #[dim]#{session_name}:#{window_index}#{window_flags}#[default] #[dim]#{pane_current_command}#[default] #[dim]#{?#{!=:#{pane_title},#{host_short}},#{pane_title},}#[default],#{session_name} #[dim]#{session_windows} windows#[default] #{?session_attached,attached,#[dim]detached#[default]} #[dim]#{window_name}#[default]}";
pub static window_switch_mode: window_mode = {
    window_mode {
        name: c"switch-mode",
        default_format: Some(WINDOW_SWITCH_DEFAULT_FORMAT),
        flags: 0,
        init: Some(window_switch_init),
        free: None,
        resize: Some(window_switch_resize),
        update: None,
        style_changed: None,
        key: Some(window_switch_key),
        key_table: None,
        command: None,
        formats: None,
        get_screen: None,
        display_screen: Some(window_switch_get_screen),
    }
};
fn window_switch_add_item(
    data: &mut window_switch_modedata,
    type_0: window_switch_type,
    session: ::core::ffi::c_int,
    winlink: ::core::ffi::c_int,
    order: &mut u_int,
    ft: &mut format_tree,
) {
    let fresh = *order;
    *order = (*order).wrapping_add(1);
    let text = format_expand_cstring(ft, &data.format);
    data.item_list.push(window_switch_itemdata {
        type_0,
        session,
        winlink,
        text,
        match_mask: None,
        score: 0,
        order: fresh,
    });
}
fn window_switch_add_session(
    data: &mut window_switch_modedata,
    s_owner: &SessionRef,
    order: &mut u_int,
) {
    let mut ft_owner = format_create(None, None, FORMAT_NONE, 0 as ::core::ffi::c_int);
    let ft = &mut *ft_owner;
    format_defaults(ft, None, Some(s_owner), (refbox::Weak::new()).clone(), None);
    window_switch_add_item(
        data,
        WINDOW_SWITCH_TYPE_SESSION,
        s_owner.id() as ::core::ffi::c_int,
        -(1 as ::core::ffi::c_int),
        order,
        ft,
    );
    drop(ft_owner);
}
fn window_switch_add_window(
    data: &mut window_switch_modedata,
    mut wl: refbox::Weak<winlink>,
    order: &mut u_int,
) {
    let Some(session_owner) = wl.try_borrow().expect("live winlink").session.upgrade() else {
        return;
    };
    let mut ft_owner = format_create(None, None, FORMAT_NONE, 0 as ::core::ffi::c_int);
    let ft = &mut *ft_owner;
    format_defaults(ft, None, Some(&session_owner), wl.clone(), None);
    window_switch_add_item(
        data,
        WINDOW_SWITCH_TYPE_WINDOW,
        session_owner.id() as ::core::ffi::c_int,
        wl.try_borrow().expect("live winlink").idx,
        order,
        ft,
    );
    drop(ft_owner);
}
fn window_switch_matches(
    items: &mut [window_switch_itemdata],
    filter: &CStr,
    width: u_int,
) -> Vec<usize> {
    let mut matches = Vec::new();
    for (index, item) in items.iter_mut().enumerate() {
        item.score = 0;
        item.match_mask = if filter.is_empty() {
            None
        } else {
            fuzzy_match_owned(filter, &item.text, width, Some(&mut item.score))
        };
        if filter.is_empty() || item.match_mask.is_some() {
            matches.push(index);
        }
    }
    matches.sort_unstable_by(|&a, &b| {
        items[b]
            .score
            .cmp(&items[a].score)
            .then_with(|| items[a].order.cmp(&items[b].order))
    });
    matches
}

fn window_switch_build(data: &mut window_switch_modedata) {
    let mut i: u_int = 0;
    let mut order: u_int = 0 as u_int;
    let mut sx: u_int = data.screen.grid().sx;
    let mut sort_crit: sort_criteria = sort_criteria {
        order: SORT_ACTIVITY,
        reversed: 0,
        order_seq: &[],
    };
    sort_crit.order = SORT_NAME;
    sort_crit.reversed = 0 as ::core::ffi::c_int;
    data.matches.clear();
    data.item_list.clear();
    match data.type_0 as ::core::ffi::c_uint {
        0 => {
            let sl = sort_get_sessions(&sort_crit);
            let ns = u_int::try_from(sl.len()).expect("too many sessions for window switch");
            i = 0 as u_int;
            while i < ns {
                window_switch_add_session(data, &sl[i as usize], &mut order);
                i = i.wrapping_add(1);
            }
        }
        1 => {
            let links = sort_get_winlinks(&sort_crit);
            for wl in links {
                window_switch_add_window(data, wl.clone(), &mut order);
            }
        }
        _ => {}
    }
    data.matches = window_switch_matches(&mut data.item_list, &data.filter, sx);
}
fn window_switch_visible(data: &window_switch_modedata) -> u_int {
    let mut sy: u_int = data.screen.grid().sy;
    if sy <= 1 as u_int {
        return 0 as u_int;
    }
    sy.wrapping_sub(1 as u_int)
}
fn window_switch_set_current(data: &mut window_switch_modedata, mut current: u_int) {
    let mut visible: u_int = window_switch_visible(data);
    if data.matches.is_empty() {
        data.current = 0 as u_int;
        data.offset = 0 as u_int;
        return;
    }
    if (current as usize) >= data.matches.len() {
        current = (data.matches.len() - 1) as u_int;
    }
    data.current = current;
    if data.current < data.offset {
        data.offset = data.current;
    } else if visible != 0 as u_int && data.current >= data.offset.wrapping_add(visible) {
        data.offset = data.current.wrapping_sub(visible).wrapping_add(1 as u_int);
    }
}
fn window_switch_data(
    wme: &refbox::Weak<window_mode_entry>,
) -> ModeDataRef<'_, window_switch_modedata> {
    ModeDataRef::new(wme.try_borrow().expect("live mode entry")).expect("switch mode payload")
}

fn window_switch_draw_screen(mut wme: refbox::Weak<window_mode_entry>) {
    let mode_pane_owner = wme
        .try_borrow()
        .expect("live mode entry")
        .wp
        .upgrade()
        .expect("mode belongs to a live pane");
    let guard_cell = window_switch_data(&wme);
    let mut guard = guard_cell.borrow_mut();
    let data = &mut *guard;
    let mut sx: u_int = data.screen.grid().sx;
    let mut i: u_int = 0;
    let mut j: u_int = 0;
    let mut sy: u_int = data.screen.grid().sy;
    let mut visible: u_int = 0;
    let mut idx: u_int = 0;
    let mut mgc: grid_cell = grid_cell {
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
    let mut sgc: grid_cell = grid_cell {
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
    let mut gc: grid_cell = grid_cell {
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
    let dgc = &grid_default_cell;
    visible = window_switch_visible(data);
    let mut ctx = screen_write_start(&mut data.screen);
    screen_write_clearscreen(&mut ctx, 8 as u_int);
    if sy <= 1 as u_int {
        screen_write_stop(ctx);
        return;
    }
    style_apply_with_options(
        &mut mgc,
        c"switch-mode-match-style",
        None,
        &OptionsScope::Pane(Rc::downgrade(&mode_pane_owner)),
    );
    style_apply_with_options(
        &mut sgc,
        c"mode-style",
        None,
        &OptionsScope::Pane(Rc::downgrade(&mode_pane_owner)),
    );
    i = 0 as u_int;
    while i < visible {
        idx = data.offset.wrapping_add(i);
        if (idx as usize) >= data.matches.len() {
            break;
        }
        let row = data.matches[idx as usize];
        let item = &data.item_list[row];
        screen_write_cursormove(
            &mut ctx,
            0 as ::core::ffi::c_int,
            i as ::core::ffi::c_int,
            0 as ::core::ffi::c_int,
        );
        if idx != data.current {
            format_draw(&mut ctx, dgc, sx, &item.text, None, 0 as ::core::ffi::c_int);
        } else {
            screen_write_clearendofline(&mut ctx, sgc.bg as u_int);
            format_draw(
                &mut ctx,
                &sgc,
                sx,
                &item.text,
                None,
                0 as ::core::ffi::c_int,
            );
        }
        if let Some(match_mask) = item.match_mask.as_deref() {
            j = 0 as u_int;
            while j < sx {
                if !(match_mask[(j >> 3 as ::core::ffi::c_int) as usize] as ::core::ffi::c_int
                    & (1 as ::core::ffi::c_int) << (j & 0x7 as u_int)
                    == 0)
                {
                    ctx.with_screen(|s| grid_get_cell(s.grid(), j, i, &mut gc));
                    gc.attr = mgc.attr;
                    gc.fg = mgc.fg;
                    gc.bg = mgc.bg;
                    screen_write_cursormove(
                        &mut ctx,
                        j as ::core::ffi::c_int,
                        i as ::core::ffi::c_int,
                        0 as ::core::ffi::c_int,
                    );
                    screen_write_cell(&mut ctx, &gc);
                }
                j = j.wrapping_add(1);
            }
        }
        i = i.wrapping_add(1);
    }
    if let Some(prompt) = data.prompt.as_ref() {
        let pdd = prompt_draw_data {
            area_x: 0 as u_int,
            area_width: sx,
            prompt_line: sy.wrapping_sub(1 as u_int),
        };
        ctx.with_screen_mut(|s| s.mode |= MODE_CURSOR);
        data.prompt_cx = prompt_draw(
            &prompt.try_borrow_mut().expect("unborrowed prompt"),
            &mut ctx,
            pdd,
        );
        screen_write_cursormove(
            &mut ctx,
            data.prompt_cx as ::core::ffi::c_int,
            sy.wrapping_sub(1 as u_int) as ::core::ffi::c_int,
            0 as ::core::ffi::c_int,
        );
    }
    screen_write_stop(ctx);
}
fn window_switch_init(
    mut wme: refbox::Weak<window_mode_entry>,
    fs: Option<&Target>,
    args: Option<&args>,
) -> bool {
    let mode_pane_owner = wme
        .try_borrow()
        .expect("live mode entry")
        .wp
        .upgrade()
        .expect("mode belongs to a live pane");
    let mut pd = prompt_create_data::default();
    let format =
        if let Some(args) = args.filter(|args| args_has(args, 'F' as i32 as u_char) != 0) {
            args_get(args, 'F' as i32 as u_char).expect("-F takes a value")
        } else {
            WINDOW_SWITCH_DEFAULT_FORMAT
        }
        .to_owned();
    let command = if let Some(args) = args.filter(|args| args_count(args) != 0 as u_int) {
        args_string(args, 0 as u_int).expect("argument 0 exists")
    } else {
        WINDOW_SWITCH_DEFAULT_COMMAND
    }
    .to_owned();
    let args = args.expect("mode arguments");
    let owner = Box::new(std::cell::RefCell::new(window_switch_modedata {
        screen: screen::empty(),
        format,
        command,
        type_0: if args_has(args, 'w' as i32 as u_char) != 0 {
            WINDOW_SWITCH_TYPE_WINDOW
        } else {
            WINDOW_SWITCH_TYPE_SESSION
        },
        filter: CString::default(),
        prompt: None,
        prompt_cx: 0,
        item_list: Vec::new(),
        matches: Vec::new(),
        current: 0,
        offset: 0,
    }));
    wme.try_borrow_mut().expect("live mode entry").boxed_data = Some(owner);
    prompt_set_options(&mut pd, fs.expect("mode target").session_handle().as_ref());
    pd.fs = fs;
    pd.prompt = c"(search) ";
    pd.input = Some(c"");
    pd.type_0 = PROMPT_TYPE_SEARCH;
    pd.flags = PROMPT_INCREMENTAL | PROMPT_NOFORMAT | PROMPT_ISMODE | PROMPT_EDITARROWS;
    let prompt_mode = wme.clone();
    pd.inputcb = Some(Box::new(move |s, key| {
        window_switch_prompt_callback(prompt_mode.clone(), s, key)
    }));
    let prompt = prompt_create(pd);
    let prompt_observer = prompt.downgrade();
    {
        let data_cell = window_switch_data(&wme);
        let mut data = data_cell.borrow_mut();
        data.prompt = Some(prompt);
        prompt_update(
            &mut prompt_observer
                .try_borrow_mut()
                .expect("live unborrowed prompt"),
            c"(search) ",
            Some(&data.filter),
        );
        let (pane_sx, pane_sy) = mode_pane_owner.screen_size(false);
        screen_init(&mut data.screen, pane_sx, pane_sy, 0 as u_int);
        window_switch_build(&mut data);
    }
    prompt_incremental_start(&prompt_observer);
    window_switch_draw_screen(wme.clone());
    true
}
fn window_switch_get_screen(
    wme: refbox::Weak<window_mode_entry>,
    visit: &mut dyn FnMut(&mut screen),
) {
    if let Some(data) = wme
        .try_borrow()
        .expect("live mode entry")
        .boxed_data_cell::<window_switch_modedata>()
    {
        if let Ok(mut data) = data.try_borrow_mut() {
            visit(&mut data.screen);
        }
    }
}

fn window_switch_resize(mut wme: refbox::Weak<window_mode_entry>, mut sx: u_int, mut sy: u_int) {
    {
        let data_cell = window_switch_data(&wme);
        let mut data = data_cell.borrow_mut();
        screen_resize(&mut data.screen, sx, sy, 0 as ::core::ffi::c_int);
        window_switch_build(&mut data);
        let current = data.current;
        window_switch_set_current(&mut data, current);
    }
    window_switch_draw_screen(wme.clone());
}
fn window_switch_run_command(
    cell: &std::cell::RefCell<window_switch_modedata>,
    client_owner: Option<&ClientRef>,
) -> ::core::ffi::c_int {
    let data = cell.borrow();
    let mut fs: Target = Target {
        flags: 0,
        s: Default::default(),
        wl: Default::default(),
        w: Default::default(),
        wp: Default::default(),
        idx: 0,
    };
    let mut s: Option<SessionRef> = None;
    let mut wl: refbox::Weak<winlink> = refbox::Weak::new();
    let mut target: Option<CString> = None;
    if data.matches.is_empty() {
        return 0 as ::core::ffi::c_int;
    }
    let row = data.matches[data.current as usize];
    let item = &data.item_list[row];
    fs = Target::clear_state(0 as ::core::ffi::c_int);
    match item.type_0 as ::core::ffi::c_uint {
        0 => {
            s = crate::session::sessions::find_by_id(item.session as u_int);
            if let Some(s_value) = s.as_ref() {
                let mut bytes = Vec::from(b"=".as_slice());
                bytes.extend_from_slice(s_value.name().as_bytes());
                bytes.push(b':');
                target = Some(CString::new(bytes).expect("session target contains no NUL"));
                fs = crate::shared::target::Target::from_session(s_value, 0 as ::core::ffi::c_int);
            }
        }
        1 => {
            s = crate::session::sessions::find_by_id(item.session as u_int);
            if let Some(s_value) = s.as_ref() {
                wl = s_value.with_winlinks(|links| winlink_find_by_index(links, item.winlink));
                if !s.is_none() && wl.is_alive() {
                    let mut bytes = Vec::from(b"=".as_slice());
                    bytes.extend_from_slice(s_value.name().as_bytes());
                    bytes.push(b':');
                    bytes.extend_from_slice(
                        (wl.try_borrow().expect("live winlink").idx as u32)
                            .to_string()
                            .as_bytes(),
                    );
                    bytes.push(b'.');
                    target = Some(CString::new(bytes).expect("window target contains no NUL"));
                    fs = crate::shared::target::Target::from_winlink(
                        wl.clone(),
                        0 as ::core::ffi::c_int,
                    );
                }
            }
        }
        _ => {}
    }
    let Some(target) = target else {
        return 0 as ::core::ffi::c_int;
    };
    let command = replace_template(
        data.command.as_c_str(),
        target.as_c_str(),
        1 as ::core::ffi::c_int,
    );
    drop(data);
    if !command.as_bytes().is_empty() {
        match compile(command.as_c_str()) {
            Ok(program) => {
                let client = client_owner.map_or_else(std::rc::Weak::new, Rc::downgrade);
                let ctx = Context::new(client, Some(&fs), None, 0 as ::core::ffi::c_int);
                enqueue(client_owner, async move {
                    let _ = crate::actions::run(program, ctx).await;
                });
            }
            Err(error) => {
                if let Some(owner) = client_owner {
                    let mut error = Some(error);
                    capitalize_error(&mut error);
                    status_message_set(
                        Some(owner),
                        -(1 as ::core::ffi::c_int),
                        1 as ::core::ffi::c_int,
                        0 as ::core::ffi::c_int,
                        0 as ::core::ffi::c_int,
                        |out| write_cstr(out, error.as_deref()),
                    );
                }
            }
        }
    }
    1 as ::core::ffi::c_int
}
fn window_switch_prompt_callback(
    mode: refbox::Weak<window_mode_entry>,
    s: Option<&CStr>,
    mut key: prompt_key_result,
) -> prompt_result {
    if !mode.is_alive() {
        return PROMPT_CLOSE;
    }
    if key as ::core::ffi::c_uint != PROMPT_KEY_HANDLED as ::core::ffi::c_int as ::core::ffi::c_uint
    {
        return PROMPT_CONTINUE;
    }
    let value = s.map_or(&[][..], CStr::to_bytes);
    let value = if s.is_some() && !value.is_empty() {
        &value[1..]
    } else {
        value
    };
    let data_cell = window_switch_data(&mode);
    let mut data = data_cell.borrow_mut();
    data.filter = CString::new(value).expect("prompt input contains no NUL");
    window_switch_build(&mut data);
    data.current = 0 as u_int;
    data.offset = 0 as u_int;
    PROMPT_CONTINUE
}
fn window_switch_key(
    mut wme: refbox::Weak<window_mode_entry>,
    client_owner: &ClientRef,
    _wl: refbox::Weak<winlink>,
    mut key: key_code,
    m: Option<&mut mouse_event>,
) {
    let mode_pane_owner = wme
        .try_borrow()
        .expect("live mode entry")
        .wp
        .upgrade()
        .expect("mode belongs to a live pane");
    let mut current_block: u64;
    let cell = window_switch_data(&wme);
    let (mut current, mut size, offset, sx, sy, prompt) = {
        let data = cell.borrow();
        (
            data.current,
            data.matches.len() as u_int,
            data.offset,
            data.screen.grid().sx,
            data.screen.grid().sy,
            data.prompt.as_ref().map(|prompt| prompt.downgrade()),
        )
    };
    let set_current = |current| window_switch_set_current(&mut cell.borrow_mut(), current);
    let mut visible: u_int = 0;
    let mut x: u_int = 0;
    let mut y: u_int = 0;
    let mut result: prompt_key_result = PROMPT_KEY_NOT_HANDLED;
    let mut redraw: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    if key as ::core::ffi::c_ulonglong & KEYC_MASK_KEY
        == KEYC_MOUSE as ::core::ffi::c_ulong as ::core::ffi::c_ulonglong
        || key as ::core::ffi::c_ulonglong & KEYC_MASK_TYPE
            >= (KEYC_TYPE_MOUSEMOVE as ::core::ffi::c_int as ::core::ffi::c_ulonglong)
                << 32 as ::core::ffi::c_int
            && key as ::core::ffi::c_ulonglong & KEYC_MASK_TYPE
                <= (KEYC_TYPE_TRIPLECLICK as ::core::ffi::c_int as ::core::ffi::c_ulonglong)
                    << 32 as ::core::ffi::c_int
    {
        let Some(m) = m else {
            return;
        };
        if mouse_at(&mode_pane_owner, m, &mut x, &mut y, 0 as ::core::ffi::c_int)
            != 0 as ::core::ffi::c_int
        {
            return;
        }
        if let Some(prompt) = prompt.as_ref().filter(|_| {
            sy != 0 as u_int
                && y == sy.wrapping_sub(1 as u_int)
                && m.b & MOUSE_MASK_BUTTONS as u_int == MOUSE_BUTTON_1 as u_int
                && m.b & MOUSE_MASK_DRAG as u_int == 0
                && !(m.b & MOUSE_MASK_BUTTONS as u_int == 3 as u_int)
        }) {
            result = prompt_mouse(
                &mut prompt.try_borrow_mut().expect("unborrowed prompt"),
                x,
                0 as u_int,
                sx,
                Some(&mut redraw),
            );
            if redraw != 0
                || result as ::core::ffi::c_uint
                    == PROMPT_KEY_HANDLED as ::core::ffi::c_int as ::core::ffi::c_uint
            {
                window_switch_draw_screen(wme.clone());
                mode_pane_owner.request_redraw(false);
            }
            return;
        }
        match key {
            38654705664 => {
                if size != 0 as u_int && current != 0 as u_int {
                    set_current(current.wrapping_sub(1 as u_int));
                }
            }
            34359738368 => {
                if size != 0 as u_int && current != size.wrapping_sub(1 as u_int) {
                    set_current(current.wrapping_add(1 as u_int));
                }
            }
            17179869440 | 47244640512 => {
                if y >= window_switch_visible(&cell.borrow()) || offset.wrapping_add(y) >= size {
                    return;
                }
                set_current(offset.wrapping_add(y));
                if key == KEYC_DOUBLECLICK1_PANE as ::core::ffi::c_ulong as key_code {
                    if window_switch_run_command(&cell, Some(client_owner)) != 0 {
                        mode_pane_owner.reset_mode();
                    }
                    return;
                }
            }
            _ => return,
        }
    } else {
        match key {
            35184372088944 | 35184372088939 => {
                key = KEYC_UP as ::core::ffi::c_ulong as key_code;
            }
            35184372088942 | 35184372088938 => {
                key = KEYC_DOWN as ::core::ffi::c_ulong as key_code;
            }
            _ => {}
        }
        match key {
            13 => {
                if window_switch_run_command(&cell, Some(client_owner)) != 0 {
                    mode_pane_owner.reset_mode();
                }
                return;
            }
            27 | 35184372088923 | 35184372088931 | 35184372088935 => {
                mode_pane_owner.reset_mode();
                return;
            }
            _ => {}
        }
        if let Some(prompt) = prompt {
            result = prompt_key(&prompt, key, &mut redraw);
            if redraw != 0 {
                window_switch_draw_screen(wme.clone());
                mode_pane_owner.request_redraw(false);
            }
            if result as ::core::ffi::c_uint
                == PROMPT_KEY_HANDLED as ::core::ffi::c_int as ::core::ffi::c_uint
                || result as ::core::ffi::c_uint
                    == PROMPT_KEY_NOT_HANDLED as ::core::ffi::c_int as ::core::ffi::c_uint
            {
                return;
            }
            let data = cell.borrow();
            current = data.current;
            size = data.matches.len() as u_int;
        }
        match key {
            8589934619 => {
                current_block = 2855313901578758422;
                match current_block {
                    10411635476396469942 => {
                        if size > 0 as u_int {
                            set_current(size.wrapping_sub(1 as u_int));
                        }
                    }
                    6377616723418564240 => {
                        if !(size == 0 as u_int) {
                            if current == size.wrapping_sub(1 as u_int) {
                                set_current(0 as u_int);
                            } else {
                                set_current(current.wrapping_add(1 as u_int));
                            }
                        }
                    }
                    10953541916736708013 => {
                        visible = window_switch_visible(&cell.borrow());
                        if current >= visible {
                            set_current(current.wrapping_sub(visible));
                        } else {
                            set_current(0 as u_int);
                        }
                    }
                    14247072322348479886 => {
                        visible = window_switch_visible(&cell.borrow());
                        set_current(current.wrapping_add(visible));
                    }
                    12328944762703010638 => {
                        set_current(0 as u_int);
                    }
                    _ => {
                        if !(size == 0 as u_int) {
                            if current == 0 as u_int {
                                set_current(size.wrapping_sub(1 as u_int));
                            } else {
                                set_current(current.wrapping_sub(1 as u_int));
                            }
                        }
                    }
                }
            }
            8589934620 => {
                current_block = 6377616723418564240;
                match current_block {
                    10411635476396469942 => {
                        if size > 0 as u_int {
                            set_current(size.wrapping_sub(1 as u_int));
                        }
                    }
                    6377616723418564240 => {
                        if !(size == 0 as u_int) {
                            if current == size.wrapping_sub(1 as u_int) {
                                set_current(0 as u_int);
                            } else {
                                set_current(current.wrapping_add(1 as u_int));
                            }
                        }
                    }
                    10953541916736708013 => {
                        visible = window_switch_visible(&cell.borrow());
                        if current >= visible {
                            set_current(current.wrapping_sub(visible));
                        } else {
                            set_current(0 as u_int);
                        }
                    }
                    14247072322348479886 => {
                        visible = window_switch_visible(&cell.borrow());
                        set_current(current.wrapping_add(visible));
                    }
                    12328944762703010638 => {
                        set_current(0 as u_int);
                    }
                    _ => {
                        if !(size == 0 as u_int) {
                            if current == 0 as u_int {
                                set_current(size.wrapping_sub(1 as u_int));
                            } else {
                                set_current(current.wrapping_sub(1 as u_int));
                            }
                        }
                    }
                }
            }
            8589934617 => {
                current_block = 10953541916736708013;
                match current_block {
                    10411635476396469942 => {
                        if size > 0 as u_int {
                            set_current(size.wrapping_sub(1 as u_int));
                        }
                    }
                    6377616723418564240 => {
                        if !(size == 0 as u_int) {
                            if current == size.wrapping_sub(1 as u_int) {
                                set_current(0 as u_int);
                            } else {
                                set_current(current.wrapping_add(1 as u_int));
                            }
                        }
                    }
                    10953541916736708013 => {
                        visible = window_switch_visible(&cell.borrow());
                        if current >= visible {
                            set_current(current.wrapping_sub(visible));
                        } else {
                            set_current(0 as u_int);
                        }
                    }
                    14247072322348479886 => {
                        visible = window_switch_visible(&cell.borrow());
                        set_current(current.wrapping_add(visible));
                    }
                    12328944762703010638 => {
                        set_current(0 as u_int);
                    }
                    _ => {
                        if !(size == 0 as u_int) {
                            if current == 0 as u_int {
                                set_current(size.wrapping_sub(1 as u_int));
                            } else {
                                set_current(current.wrapping_sub(1 as u_int));
                            }
                        }
                    }
                }
            }
            8589934616 => {
                current_block = 14247072322348479886;
                match current_block {
                    10411635476396469942 => {
                        if size > 0 as u_int {
                            set_current(size.wrapping_sub(1 as u_int));
                        }
                    }
                    6377616723418564240 => {
                        if !(size == 0 as u_int) {
                            if current == size.wrapping_sub(1 as u_int) {
                                set_current(0 as u_int);
                            } else {
                                set_current(current.wrapping_add(1 as u_int));
                            }
                        }
                    }
                    10953541916736708013 => {
                        visible = window_switch_visible(&cell.borrow());
                        if current >= visible {
                            set_current(current.wrapping_sub(visible));
                        } else {
                            set_current(0 as u_int);
                        }
                    }
                    14247072322348479886 => {
                        visible = window_switch_visible(&cell.borrow());
                        set_current(current.wrapping_add(visible));
                    }
                    12328944762703010638 => {
                        set_current(0 as u_int);
                    }
                    _ => {
                        if !(size == 0 as u_int) {
                            if current == 0 as u_int {
                                set_current(size.wrapping_sub(1 as u_int));
                            } else {
                                set_current(current.wrapping_sub(1 as u_int));
                            }
                        }
                    }
                }
            }
            8589934614 => {
                current_block = 12328944762703010638;
                match current_block {
                    10411635476396469942 => {
                        if size > 0 as u_int {
                            set_current(size.wrapping_sub(1 as u_int));
                        }
                    }
                    6377616723418564240 => {
                        if !(size == 0 as u_int) {
                            if current == size.wrapping_sub(1 as u_int) {
                                set_current(0 as u_int);
                            } else {
                                set_current(current.wrapping_add(1 as u_int));
                            }
                        }
                    }
                    10953541916736708013 => {
                        visible = window_switch_visible(&cell.borrow());
                        if current >= visible {
                            set_current(current.wrapping_sub(visible));
                        } else {
                            set_current(0 as u_int);
                        }
                    }
                    14247072322348479886 => {
                        visible = window_switch_visible(&cell.borrow());
                        set_current(current.wrapping_add(visible));
                    }
                    12328944762703010638 => {
                        set_current(0 as u_int);
                    }
                    _ => {
                        if !(size == 0 as u_int) {
                            if current == 0 as u_int {
                                set_current(size.wrapping_sub(1 as u_int));
                            } else {
                                set_current(current.wrapping_sub(1 as u_int));
                            }
                        }
                    }
                }
            }
            8589934615 => {
                current_block = 10411635476396469942;
                match current_block {
                    10411635476396469942 => {
                        if size > 0 as u_int {
                            set_current(size.wrapping_sub(1 as u_int));
                        }
                    }
                    6377616723418564240 => {
                        if !(size == 0 as u_int) {
                            if current == size.wrapping_sub(1 as u_int) {
                                set_current(0 as u_int);
                            } else {
                                set_current(current.wrapping_add(1 as u_int));
                            }
                        }
                    }
                    10953541916736708013 => {
                        visible = window_switch_visible(&cell.borrow());
                        if current >= visible {
                            set_current(current.wrapping_sub(visible));
                        } else {
                            set_current(0 as u_int);
                        }
                    }
                    14247072322348479886 => {
                        visible = window_switch_visible(&cell.borrow());
                        set_current(current.wrapping_add(visible));
                    }
                    12328944762703010638 => {
                        set_current(0 as u_int);
                    }
                    _ => {
                        if !(size == 0 as u_int) {
                            if current == 0 as u_int {
                                set_current(size.wrapping_sub(1 as u_int));
                            } else {
                                set_current(current.wrapping_sub(1 as u_int));
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    window_switch_draw_screen(wme.clone());
    mode_pane_owner.request_redraw(false);
}

#[cfg(test)]
mod match_tests {
    use super::{
        CStr, PROMPT_CLOSE, PROMPT_KEY_HANDLED, WINDOW_SWITCH_TYPE_SESSION, u_int,
        window_mode_entry, window_switch_itemdata, window_switch_matches, window_switch_mode,
        window_switch_prompt_callback,
    };

    fn row(text: &CStr, order: u_int) -> window_switch_itemdata {
        window_switch_itemdata {
            type_0: WINDOW_SWITCH_TYPE_SESSION,
            session: 0,
            winlink: 0,
            text: text.to_owned(),
            match_mask: None,
            score: 0,
            order,
        }
    }

    #[test]
    fn cached_prompt_input_rejects_a_released_mode() {
        let mode = refbox::RefBox::new(window_mode_entry {
            wp: std::rc::Weak::new(),
            swp: std::rc::Weak::new(),
            mode: &window_switch_mode,
            boxed_data: None,
            data_owner: None,
            prefix: 0,
            kill: 0,
            unzoom: false,
        });
        let observer = mode.downgrade();
        drop(mode);
        assert_eq!(
            window_switch_prompt_callback(observer, Some(c"query"), PROMPT_KEY_HANDLED),
            PROMPT_CLOSE,
        );
    }

    #[test]
    fn matches_rank_rows_and_refresh_after_list_changes() {
        let mut rows = vec![row(c"same", 9), row(c"other", 1), row(c"same", 2)];
        assert_eq!(window_switch_matches(&mut rows, c"same", 80), [2, 0]);
        assert!(rows[0].match_mask.is_some());
        assert!(rows[1].match_mask.is_none());
        rows.push(row(c"same", 0));
        assert_eq!(window_switch_matches(&mut rows, c"same", 80), [3, 2, 0]);
        assert_eq!(window_switch_matches(&mut rows, c"", 80), [3, 1, 2, 0]);
        assert!(rows
            .iter()
            .all(|row| row.match_mask.is_none() && row.score == 0));
        rows = vec![row(c"new", 0)];
        assert!(window_switch_matches(&mut rows, c"same", 80).is_empty());
        assert_eq!(window_switch_matches(&mut rows, c"new", 80), [0]);
    }
}
