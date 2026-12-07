//! Authoritative screen declarations, shared by the C translation units.

use super::{
    abi::{bitstr_t, u_int},
    display::{progress_bar, screen_cursor_style},
    grid::{grid, grid_cell},
    screen_write::screen_write_cline,
};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::ffi::CString;
use std::io::Write;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct SixelImage {
    pub x: u_int,
    pub y: u_int,
    pub rows: u_int,
    pub seq: Rc<Vec<u8>>,
}

#[derive(Clone, Debug)]
pub struct KittyPlacement {
    pub placement_id: u32,
    pub x: u_int,
    pub y: i32,
    pub cols: u_int,
    pub rows: u_int,
    pub params: BTreeMap<String, String>,
}

impl KittyPlacement {
    pub fn format_seq(&self, outer_id: u32) -> Vec<u8> {
        self.format_seq_clipped(outer_id, None, 0, self.rows, self.cols)
    }

    pub fn format_seq_clipped(
        &self,
        outer_id: u32,
        pixel_size: Option<(u32, u32)>,
        clip_top_rows: u32,
        visible_rows: u32,
        visible_cols: u32,
    ) -> Vec<u8> {
        let mut out = Vec::with_capacity(96);
        let _ = write!(out, "\x1B_Ga=p,i={outer_id},q=2,C=1");
        let v_clipped = clip_top_rows > 0 || visible_rows < self.rows;
        let h_clipped = visible_cols < self.cols;
        let clipped = v_clipped || h_clipped;
        for (k, v) in &self.params {
            if matches!(k.as_str(), "a" | "i" | "I" | "m" | "q" | "C") {
                continue;
            }
            if clipped && matches!(k.as_str(), "r" | "c") {
                continue;
            }
            if v_clipped && matches!(k.as_str(), "y" | "h") {
                continue;
            }
            if h_clipped && matches!(k.as_str(), "x" | "w") {
                continue;
            }
            out.push(b',');
            out.extend_from_slice(k.as_bytes());
            out.push(b'=');
            out.extend_from_slice(v.as_bytes());
        }
        if clipped {
            let eff_cols = visible_cols.max(1);
            let eff_rows = visible_rows.max(1);
            let _ = write!(out, ",c={eff_cols},r={eff_rows}");
            if let Some((img_w, img_h)) = pixel_size {
                if h_clipped && img_w > 0 && self.cols > 0 {
                    let orig_x = self
                        .params
                        .get("x")
                        .and_then(|v| v.parse::<u32>().ok())
                        .unwrap_or(0)
                        .min(img_w);
                    let orig_w = self
                        .params
                        .get("w")
                        .and_then(|v| v.parse::<u32>().ok())
                        .filter(|&v| v > 0)
                        .unwrap_or(img_w.saturating_sub(orig_x))
                        .min(img_w.saturating_sub(orig_x));
                    if orig_w > 0 {
                        let new_w = ((u64::from(orig_w) * u64::from(eff_cols))
                            / u64::from(self.cols))
                        .max(1) as u32;
                        let new_w = new_w.min(img_w.saturating_sub(orig_x)).max(1);
                        if orig_x > 0 {
                            let _ = write!(out, ",x={orig_x}");
                        }
                        let _ = write!(out, ",w={new_w}");
                    }
                }
                if v_clipped && img_h > 0 && self.rows > 0 {
                    let orig_y = self
                        .params
                        .get("y")
                        .and_then(|v| v.parse::<u32>().ok())
                        .unwrap_or(0)
                        .min(img_h);
                    let orig_h = self
                        .params
                        .get("h")
                        .and_then(|v| v.parse::<u32>().ok())
                        .filter(|&v| v > 0)
                        .unwrap_or(img_h.saturating_sub(orig_y))
                        .min(img_h.saturating_sub(orig_y));
                    if orig_h > 0 {
                        let y_off = ((u64::from(orig_h) * u64::from(clip_top_rows))
                            / u64::from(self.rows)) as u32;
                        let new_y = orig_y.saturating_add(y_off).min(img_h.saturating_sub(1));
                        let new_h = ((u64::from(orig_h) * u64::from(eff_rows))
                            / u64::from(self.rows))
                        .max(1) as u32;
                        let new_h = new_h.min(img_h.saturating_sub(new_y)).max(1);
                        let _ = write!(out, ",y={new_y},h={new_h}");
                    }
                }
            }
        }
        out.extend_from_slice(b"\x1B\\");
        out
    }
}

#[derive(Clone, Debug)]
pub struct KittyImage {
    pub pane_id: u32,
    pub outer_id: u32,
    pub pixel_size: Option<(u32, u32)>,
    pub transmit_params: BTreeMap<String, String>,
    pub payload: Rc<Vec<u8>>,
    pub placements: Vec<KittyPlacement>,
    pub placement_ids: HashSet<u32>,
}

impl KittyImage {
    pub fn format_transmit_stream(&self) -> Vec<u8> {
        const MAX_CHUNK: usize = 4096;
        let mut header = Vec::with_capacity(64);
        let _ = write!(header, "\x1B_Ga=t,i={},q=2", self.outer_id);
        for (k, v) in &self.transmit_params {
            if matches!(k.as_str(), "a" | "i" | "I" | "m" | "q") {
                continue;
            }
            header.push(b',');
            header.extend_from_slice(k.as_bytes());
            header.push(b'=');
            header.extend_from_slice(v.as_bytes());
        }
        if self.payload.len() <= MAX_CHUNK {
            if !self.payload.is_empty() {
                header.push(b';');
                header.extend_from_slice(&self.payload);
            }
            header.extend_from_slice(b"\x1B\\");
            return header;
        }
        let n_chunks = self.payload.len().div_ceil(MAX_CHUNK);
        let mut out = Vec::with_capacity(header.len() + self.payload.len() + n_chunks * 16);
        let last_idx = n_chunks - 1;
        for (idx, chunk) in self.payload.chunks(MAX_CHUNK).enumerate() {
            if idx == 0 {
                out.extend_from_slice(&header);
                out.extend_from_slice(b",m=1;");
            } else if idx == last_idx {
                out.extend_from_slice(b"\x1B_Gq=2,m=0;");
            } else {
                out.extend_from_slice(b"\x1B_Gq=2,m=1;");
            }
            out.extend_from_slice(chunk);
            out.extend_from_slice(b"\x1B\\");
        }
        out
    }
}

#[derive(Clone, Debug, Default)]
pub struct KittyPending {
    pub outer_id: u32,
    pub flushed: usize,
    pub params: BTreeMap<String, String>,
    pub payload: Vec<u8>,
    pub x: u_int,
    pub y: u_int,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct screen_sel {
    pub hidden: ::core::ffi::c_int,
    pub rectangle: ::core::ffi::c_int,
    pub modekeys: ::core::ffi::c_int,
    pub sx: u_int,
    pub sy: u_int,
    pub ex: u_int,
    pub ey: u_int,
    pub clipx: u_int,
    pub cell: grid_cell,
}
#[derive(Default)]
#[repr(C)]
pub struct screen {
    pub title: CString,
    pub path: Option<CString>,
    pub titles: VecDeque<CString>,
    pub grid: Option<Box<grid>>,
    pub cx: u_int,
    pub cy: u_int,
    pub cstyle: screen_cursor_style,
    pub default_cstyle: screen_cursor_style,
    pub ccolour: ::core::ffi::c_int,
    pub default_ccolour: ::core::ffi::c_int,
    pub rupper: u_int,
    pub rlower: u_int,
    pub mode: ::core::ffi::c_int,
    pub default_mode: ::core::ffi::c_int,
    pub saved_cx: u_int,
    pub saved_cy: u_int,
    pub saved_grid: Option<Box<grid>>,
    pub saved_cell: grid_cell,
    pub saved_flags: ::core::ffi::c_int,
    pub tabs: Vec<bitstr_t>,
    pub sel: Option<Box<screen_sel>>,
    pub write_list: Option<Box<[screen_write_cline]>>,
    pub hyperlinks: Option<crate::hyperlinks::HyperlinksRef>,
    pub progress_bar: progress_bar,
    pub program_status: Option<tiri_vt::ProgramStatus>,
    pub sixel_images: Vec<SixelImage>,
    pub kitty_images: Vec<KittyImage>,
    pub saved_sixel_images: Vec<SixelImage>,
    pub saved_kitty_images: Vec<KittyImage>,
    pub kitty_pending: Option<KittyPending>,
}

/// Owned display state used after releasing the screen's owner or component borrow.
/// In particular, overlay callbacks must not return pointers into their screen.
#[derive(Clone, Copy)]
pub struct ScreenMode {
    pub cx: u_int,
    pub cy: u_int,
    pub mode: ::core::ffi::c_int,
    pub default_mode: ::core::ffi::c_int,
    pub cstyle: screen_cursor_style,
    pub default_cstyle: screen_cursor_style,
    pub ccolour: ::core::ffi::c_int,
    pub default_ccolour: ::core::ffi::c_int,
}

impl From<&screen> for ScreenMode {
    fn from(screen: &screen) -> Self {
        Self {
            cx: screen.cx,
            cy: screen.cy,
            mode: screen.mode,
            default_mode: screen.default_mode,
            cstyle: screen.cstyle,
            default_cstyle: screen.default_cstyle,
            ccolour: screen.ccolour,
            default_ccolour: screen.default_ccolour,
        }
    }
}

impl screen {
    pub(crate) fn write_rows(&self) -> &[screen_write_cline] {
        self.write_list
            .as_deref()
            .expect("screen write rows are initialized")
    }

    pub(crate) fn write_rows_mut(&mut self) -> &mut [screen_write_cline] {
        self.write_list
            .as_deref_mut()
            .expect("screen write rows are initialized")
    }

    pub fn grid(&self) -> &grid {
        self.grid.as_deref().expect("screen is initialized")
    }

    pub fn grid_mut(&mut self) -> &mut grid {
        self.grid.as_deref_mut().expect("screen is initialized")
    }

    /// A valid empty record for paths that initialize a screen in place.
    /// All scalar and pointer fields retain their translated zero state while
    /// the drop-bearing owners are initialized with their Rust invariants.
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn clear_images(&mut self) {
        self.sixel_images.clear();
        self.kitty_images.clear();
        self.kitty_pending = None;
    }

    pub fn kitty_outer_ids(&self) -> Vec<u32> {
        self.kitty_images.iter().map(|img| img.outer_id).collect()
    }

    pub fn scroll_images_up(
        &mut self,
        rupper: u_int,
        rlower: u_int,
        lines: u_int,
    ) -> Vec<(u32, bool)> {
        let mut evicted = Vec::new();
        if lines == 0 {
            return evicted;
        }
        self.sixel_images.retain_mut(|img| {
            if img.y < rupper || img.y > rlower {
                return true;
            }
            if img.y >= rupper.saturating_add(lines) {
                img.y -= lines;
                true
            } else {
                false
            }
        });
        let top = rupper as i32;
        let bottom = rlower as i32;
        let delta = lines as i32;
        self.kitty_images.retain_mut(|img| {
            let had_placements = !img.placements.is_empty();
            img.placements.retain_mut(|p| {
                let p_bottom = p.y.saturating_add(p.rows.max(1) as i32);
                if p.y > bottom || p_bottom <= top {
                    return true;
                }
                p.y = p.y.saturating_sub(delta);
                p.y.saturating_add(p.rows.max(1) as i32) > top
            });
            if had_placements && img.placements.is_empty() {
                let free = img.pane_id == 0;
                evicted.push((img.outer_id, free));
                !free
            } else {
                true
            }
        });
        evicted
    }

    pub fn scroll_images_down(
        &mut self,
        rupper: u_int,
        rlower: u_int,
        lines: u_int,
    ) -> Vec<(u32, bool)> {
        let mut evicted = Vec::new();
        if lines == 0 {
            return evicted;
        }
        self.sixel_images.retain_mut(|img| {
            if img.y < rupper || img.y > rlower {
                return true;
            }
            let next_y = img.y.saturating_add(lines);
            if next_y <= rlower {
                img.y = next_y;
                true
            } else {
                false
            }
        });
        let top = rupper as i32;
        let bottom = rlower as i32;
        let delta = lines as i32;
        self.kitty_images.retain_mut(|img| {
            let had_placements = !img.placements.is_empty();
            img.placements.retain_mut(|p| {
                let p_bottom = p.y.saturating_add(p.rows.max(1) as i32);
                if p.y > bottom || p_bottom <= top {
                    return true;
                }
                p.y = p.y.saturating_add(delta);
                p.y <= bottom
            });
            if had_placements && img.placements.is_empty() {
                let free = img.pane_id == 0;
                evicted.push((img.outer_id, free));
                !free
            } else {
                true
            }
        });
        evicted
    }

    pub fn clear_images_from(&mut self, cx: u_int, cy: u_int) -> Vec<(u32, bool)> {
        let mut evicted = Vec::new();
        self.sixel_images.retain(|img| {
            let img_bottom = img.y.saturating_add(img.rows.max(1));
            !(img_bottom > cy.saturating_add(1) || (img_bottom > cy && (img.y > cy || img.x >= cx)))
        });
        let cy_i = cy as i32;
        self.kitty_images.retain_mut(|img| {
            let had_placements = !img.placements.is_empty();
            img.placements.retain(|p| {
                let p_bottom = p.y.saturating_add(p.rows.max(1) as i32);
                let intersects = p_bottom > cy_i.saturating_add(1)
                    || (p_bottom > cy_i
                        && (p.y > cy_i || p.x.saturating_add(p.cols.max(1)) > cx));
                !intersects
            });
            if had_placements && img.placements.is_empty() {
                let free = img.pane_id == 0 || (cx == 0 && cy == 0);
                evicted.push((img.outer_id, free));
                !free
            } else {
                true
            }
        });
        evicted
    }

    pub fn clear_images_to(&mut self, cx: u_int, cy: u_int) -> Vec<(u32, bool)> {
        let mut evicted = Vec::new();
        self.sixel_images
            .retain(|img| !(img.y < cy || (img.y == cy && img.x <= cx)));
        let cy_i = cy as i32;
        self.kitty_images.retain_mut(|img| {
            let had_placements = !img.placements.is_empty();
            img.placements
                .retain(|p| !(p.y < cy_i || (p.y == cy_i && p.x <= cx)));
            if had_placements && img.placements.is_empty() {
                let free = img.pane_id == 0;
                evicted.push((img.outer_id, free));
                !free
            } else {
                true
            }
        });
        evicted
    }
}

pub const MODE_BRACKETPASTE: ::core::ffi::c_int = 0x400 as ::core::ffi::c_int;
pub const MODE_CURSOR: ::core::ffi::c_int = 0x1 as ::core::ffi::c_int;
pub const MODE_INSERT: ::core::ffi::c_int = 0x2 as ::core::ffi::c_int;
pub const MODE_KCURSOR: ::core::ffi::c_int = 0x4 as ::core::ffi::c_int;
pub const MODE_KKEYPAD: ::core::ffi::c_int = 0x8 as ::core::ffi::c_int;
pub const MODE_WRAP: ::core::ffi::c_int = 0x10 as ::core::ffi::c_int;
pub const MODE_MOUSE_STANDARD: ::core::ffi::c_int = 0x20 as ::core::ffi::c_int;
pub const MODE_MOUSE_BUTTON: ::core::ffi::c_int = 0x40 as ::core::ffi::c_int;
pub const MODE_CURSOR_BLINKING: ::core::ffi::c_int = 0x80 as ::core::ffi::c_int;
pub const MODE_MOUSE_UTF8: ::core::ffi::c_int = 0x100 as ::core::ffi::c_int;
pub const MODE_MOUSE_SGR: ::core::ffi::c_int = 0x200 as ::core::ffi::c_int;
pub const MODE_FOCUSON: ::core::ffi::c_int = 0x800 as ::core::ffi::c_int;
pub const MODE_MOUSE_ALL: ::core::ffi::c_int = 0x1000 as ::core::ffi::c_int;
pub const MODE_ORIGIN: ::core::ffi::c_int = 0x2000 as ::core::ffi::c_int;
pub const MODE_KEYS_EXTENDED: ::core::ffi::c_int = 32768;
pub const MODE_CURSOR_VERY_VISIBLE: ::core::ffi::c_int = 0x10000 as ::core::ffi::c_int;
pub const MODE_CURSOR_BLINKING_SET: ::core::ffi::c_int = 0x20000 as ::core::ffi::c_int;
pub const MODE_KEYS_EXTENDED_2: ::core::ffi::c_int = 262144;
pub const MODE_THEME_UPDATES: ::core::ffi::c_int = 0x80000 as ::core::ffi::c_int;
pub const MODE_SYNC: ::core::ffi::c_int = 0x100000 as ::core::ffi::c_int;
pub const ALL_MOUSE_MODES: ::core::ffi::c_int =
    MODE_MOUSE_STANDARD | MODE_MOUSE_BUTTON | MODE_MOUSE_ALL;
pub const EXTENDED_KEY_MODES: ::core::ffi::c_int = MODE_KEYS_EXTENDED | MODE_KEYS_EXTENDED_2;
pub const MODE_CRLF: ::core::ffi::c_int = 0x4000 as ::core::ffi::c_int;
pub const ALL_MODES: ::core::ffi::c_int = 0xffffff as ::core::ffi::c_int;
pub const CURSOR_MODES: ::core::ffi::c_int =
    MODE_CURSOR | MODE_CURSOR_BLINKING | MODE_CURSOR_VERY_VISIBLE;

#[cfg(test)]
mod kitty_screen_tests {
    use super::{KittyImage, KittyPlacement, screen};
    use std::collections::{BTreeMap, HashSet};
    use std::rc::Rc;

    fn sample_image(pane_id: u32, outer_id: u32, x: u32, y: i32, cols: u32, rows: u32) -> KittyImage {
        KittyImage {
            pane_id,
            outer_id,
            pixel_size: Some((800, 600)),
            transmit_params: BTreeMap::from([("f".to_owned(), "100".to_owned())]),
            payload: Rc::new(b"AAAA".to_vec()),
            placements: vec![KittyPlacement {
                placement_id: 0,
                x,
                y,
                cols,
                rows,
                params: BTreeMap::from([("c".to_owned(), cols.to_string())]),
            }],
            placement_ids: HashSet::new(),
        }
    }

    #[test]
    fn format_seq_clipped_always_sets_c1_and_crops_top_slice() {
        let img = sample_image(0, 100, 0, -5, 60, 20);
        let p = &img.placements[0];

        let unclipped = String::from_utf8(p.format_seq(100)).unwrap();
        assert!(unclipped.contains("a=p,i=100,q=2,C=1"), "{unclipped}");
        assert!(unclipped.contains(",c=60"), "{unclipped}");

        let clipped =
            String::from_utf8(p.format_seq_clipped(100, img.pixel_size, 5, 15, 60)).unwrap();
        assert!(clipped.contains("a=p,i=100,q=2,C=1"), "{clipped}");
        assert!(clipped.contains(",c=60,r=15"), "{clipped}");
        assert!(clipped.contains(",y=150,h=450"), "{clipped}");

        let h_clipped =
            String::from_utf8(p.format_seq_clipped(100, img.pixel_size, 0, 20, 30)).unwrap();
        assert!(h_clipped.contains("a=p,i=100,q=2,C=1"), "{h_clipped}");
        assert!(h_clipped.contains(",c=30,r=20"), "{h_clipped}");
        assert!(h_clipped.contains(",w=400"), "{h_clipped}");
    }

    #[test]
    fn scroll_images_up_retains_partially_visible_and_evicts_when_bottom_passes_top() {
        let mut s = screen::empty();
        s.kitty_images.push(sample_image(0, 100, 0, 0, 60, 10));
        s.kitty_images.push(sample_image(7, 101, 0, 0, 60, 10));

        // Scroll up 4 lines: 6 rows still visible -> kept at y = -4, nothing evicted.
        assert!(s.scroll_images_up(0, 23, 4).is_empty());
        assert_eq!(s.kitty_images[0].placements[0].y, -4);
        assert_eq!(s.kitty_images[1].placements[0].y, -4);

        // Scroll up 6 more lines: bottom reaches 0 -> both placements evicted.
        // pane_id == 0 frees data (true); pane_id == 7 keeps image data (false).
        let evicted = s.scroll_images_up(0, 23, 6);
        assert_eq!(evicted, vec![(100, true), (101, false)]);
        assert_eq!(s.kitty_images.len(), 1);
        assert_eq!(s.kitty_images[0].outer_id, 101);
        assert!(s.kitty_images[0].placements.is_empty());
    }

    #[test]
    fn clear_images_from_and_to_respect_cursor_boundaries() {
        let mut s = screen::empty();
        s.kitty_images.push(sample_image(0, 100, 0, 1, 10, 2)); // rows 1..3
        s.kitty_images.push(sample_image(0, 101, 0, 10, 10, 2)); // rows 10..12

        // ED 0 at row 5 clears only image at row 10.
        let evicted = s.clear_images_from(0, 5);
        assert_eq!(evicted, vec![(101, true)]);
        assert_eq!(s.kitty_images.len(), 1);
        assert_eq!(s.kitty_images[0].outer_id, 100);

        // Add image at row 10 back; ED 1 at row 5 clears only image at row 1.
        s.kitty_images.push(sample_image(0, 102, 0, 10, 10, 2));
        let evicted = s.clear_images_to(0, 5);
        assert_eq!(evicted, vec![(100, true)]);
        assert_eq!(s.kitty_images.len(), 1);
        assert_eq!(s.kitty_images[0].outer_id, 102);
    }
}
