//! Floating Stack & Pinned Capture overlay for Blurb.
//!
//! Renders a neat, machined dark-glass box that hovers in any of the **5 magnetic zones**
//! (4 screen corners + Top Middle):
//! - **Top Left**, **Top Middle** (below notch), **Top Right**, **Bottom Left**, **Bottom Right**.
//! - **Inertial motion**: dragging the box tilts it with velocity, trails stacked back cards
//!   behind with physical lag, and snaps into the target corner with a spring settle.
//! - **Unlimited O(1) stacking**: only the top 4 boxes paint and only the top 6 retain live
//!   GPU textures (`768×540` max), keeping memory flat and rendering at 120fps even with 100+ captures.
//! - **Pin Hold (`📌`)**: click the pin icon on the top bar (or press `P`) to hold the stack
//!   in place indefinitely; grab the framed screenshot itself to drag the PNG into any app.

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rune::{
    Align, Color, Cursor, Cx, DragItem, El, Haptic, Key, KeyEvent, MagnifyEvent, OverlayPlacement,
    Phase, Pixels, ScreenEdge, Shadow, Spring, SpringPair, SurfaceFit, SystemMaterial,
    Transition, Tx, col, el, row, text,
};

use crate::imaging::RgbaBuffer;
pub use crate::model::{PinDock, PinStyle};
use crate::model::FontPreset;
use crate::sound::{TactileCue, haptic, trigger};
use crate::storage::save_store_async;
use crate::ui::actions::{SharedHandles, copy_pin_image, open_annotate_for_id};
use crate::ui::icons::{icon_close, icon_copy, icon_opacity, icon_pencil, icon_pin};
use crate::ui::theme::{
    R_CARD, R_CTRL, R_FRAME, SPRING_SNAPPY, ThemePreset, TypeScale, chassis_shadow_ambient,
    chassis_shadow_contact, h_seam, inset_top_light,
};

/// Extra canvas breathing room around the box for stacked depth cards, tilt, and drop shadows.
pub const PIN_STACK_PAD_X: f32 = 34.0;
pub const PIN_STACK_PAD_Y: f32 = 30.0;
/// Neat box chrome geometry (Framed variant): integrated header + crisp bezel around screenshot.
const BOX_HEADER_H: f32 = 28.0;
const BOX_BEZEL: f32 = 4.0;
/// Extra height added to the box when the split-stack thumbnail picker tray is open.
const SPLIT_TRAY_H: f32 = 66.0;
pub const PIN_MIN_ZOOM: f32 = 0.65;
pub const PIN_MAX_ZOOM: f32 = 1.90;
/// Top clearance below the MacBook camera notch / menu bar.
pub const PIN_NOTCH_MARGIN_TOP: f32 = 42.0;
/// Bottom and corner screen edge clearances.
pub const PIN_BOTTOM_MARGIN: f32 = 22.0;
pub const PIN_CORNER_INSET: f32 = 16.0;
/// Maximum number of boxes rendered visually in the stack fan (top + 3 behind).
const PIN_VISIBLE_DEPTH: usize = 4;
/// Number of top cards that keep live GPU textures resident (O(1) VRAM for unlimited stacks).
pub const PIN_GPU_CACHE_DEPTH: usize = 6;
/// Max GPU texture dimensions for floating stack cards (2× Retina for compact box = ~1.6MB).
pub const PIN_TEX_MAX_W: u32 = 768;
pub const PIN_TEX_MAX_H: u32 = 540;

pub fn dock_placement(dock: PinDock) -> OverlayPlacement {
    match dock {
        PinDock::TopLeft => OverlayPlacement::Edge {
            edge: ScreenEdge::Top,
            margin: PIN_NOTCH_MARGIN_TOP,
            align: Align::Start,
            inset: PIN_CORNER_INSET,
        },
        PinDock::BelowNotch => OverlayPlacement::Edge {
            edge: ScreenEdge::Top,
            margin: PIN_NOTCH_MARGIN_TOP,
            align: Align::Center,
            inset: 0.0,
        },
        PinDock::TopRight => OverlayPlacement::Edge {
            edge: ScreenEdge::Top,
            margin: PIN_NOTCH_MARGIN_TOP,
            align: Align::End,
            inset: PIN_CORNER_INSET,
        },
        PinDock::BottomLeft => OverlayPlacement::Edge {
            edge: ScreenEdge::Bottom,
            margin: PIN_BOTTOM_MARGIN,
            align: Align::Start,
            inset: PIN_CORNER_INSET,
        },
        PinDock::BottomRight => OverlayPlacement::Edge {
            edge: ScreenEdge::Bottom,
            margin: PIN_BOTTOM_MARGIN,
            align: Align::End,
            inset: PIN_CORNER_INSET,
        },
    }
}

/// Logical top-left origin of the overlay canvas when docked on a display of `display` size.
pub fn dock_origin_for(dock: PinDock, display: (f32, f32), canvas: (f32, f32)) -> (f32, f32) {
    let (dw, dh) = display;
    let (cw, ch) = canvas;
    match dock {
        PinDock::TopLeft => (PIN_CORNER_INSET, PIN_NOTCH_MARGIN_TOP),
        PinDock::BelowNotch => (((dw - cw) * 0.5).max(12.0), PIN_NOTCH_MARGIN_TOP),
        PinDock::TopRight => ((dw - cw - PIN_CORNER_INSET).max(12.0), PIN_NOTCH_MARGIN_TOP),
        PinDock::BottomLeft => (
            PIN_CORNER_INSET,
            (dh - ch - PIN_BOTTOM_MARGIN).max(PIN_NOTCH_MARGIN_TOP),
        ),
        PinDock::BottomRight => (
            (dw - cw - PIN_CORNER_INSET).max(12.0),
            (dh - ch - PIN_BOTTOM_MARGIN).max(PIN_NOTCH_MARGIN_TOP),
        ),
    }
}

/// Finds the nearest of the 5 magnetic dock zones (4 corners + Top Middle) on `display`.
pub fn nearest_dock_for(center: (f32, f32), display: (f32, f32)) -> PinDock {
    let dw = display.0.max(1.0);
    let dh = display.1.max(1.0);
    let nx = (center.0 / dw).clamp(0.0, 1.0);
    let ny = (center.1 / dh).clamp(0.0, 1.0);

    let anchors: [(PinDock, f32, f32); 5] = [
        (PinDock::TopLeft, 0.14, 0.16),
        (PinDock::BelowNotch, 0.50, 0.14),
        (PinDock::TopRight, 0.86, 0.16),
        (PinDock::BottomLeft, 0.18, 0.84),
        (PinDock::BottomRight, 0.82, 0.84),
    ];

    anchors
        .into_iter()
        .min_by(|a, b| {
            let da = (nx - a.1).powi(2) + (ny - a.2).powi(2);
            let db = (nx - b.1).powi(2) + (ny - b.2).powi(2);
            da.total_cmp(&db)
        })
        .map(|(dock, _, _)| dock)
        .unwrap_or(PinDock::TopLeft)
}

fn dock_fan_dir(dock: PinDock) -> (f32, f32) {
    match dock {
        PinDock::TopLeft => (1.0, 1.0),
        PinDock::BelowNotch => (0.0, 1.0),
        PinDock::TopRight => (-1.0, 1.0),
        PinDock::BottomLeft => (1.0, -1.0),
        PinDock::BottomRight => (-1.0, -1.0),
    }
}

/// One capture inside the floating stack.
#[derive(Clone)]
pub struct PinnedCard {
    pub uid: u64,
    pub item_id: Option<u64>,
    pub image_path: String,
    /// Resident GPU texture for the top 6 cards; `None` for deeper cards until cycled forward.
    pub pixels: Option<Pixels>,
    /// Natural logical display size of the inner screenshot viewport at `zoom == 1.0`.
    pub base_size: (f32, f32),
}

pub struct PinOverlayState {
    pub theme: ThemePreset,
    pub font: FontPreset,
    /// Stacked captures (`stack.last()` is the active top card). Unlimited depth with O(1) VRAM.
    pub stack: Vec<PinnedCard>,
    next_uid: u64,
    /// UIDs currently being lazily reloaded off-thread after cycling deep into a huge stack.
    reloading_uids: HashSet<u64>,
    /// Current magnetic dock zone (4 corners + Top Middle, persisted in `StoreData::pin_dock`).
    pub dock: PinDock,
    /// Visual presentation (`Clean` hover-only chrome vs `Framed` persistent header).
    pub style: PinStyle,
    /// Live dock preview target while the user is dragging the box.
    pub drag_target_dock: Option<PinDock>,
    /// Incremented whenever the box snaps to a new dock zone to play a fresh spring settle.
    dock_snap_gen: u64,
    /// Velocity-driven inertial tilt (radians) while dragging the box.
    drag_tilt: f32,
    /// Velocity-driven inertial trailing offset for stacked back cards while dragging.
    drag_lag: [f32; 2],
    /// When `true`, the stack is pinned/held in place and will not auto-hide.
    pub pinned_hold: bool,
    /// When `true` (and `stack.len() > 1`), splits the stack open into a scrollable thumbnail
    /// picker strip so you can pick or drag out any capture directly.
    pub expanded: bool,
    pub auto_hide_secs: u64,
    auto_hide_gen: u64,
    pub zoom: f32,
    pub ghost_dim: bool,
    pub hovered: bool,
    pub copied_flash: bool,
    /// Free screen origin only while actively dragging to push the box to another zone.
    pub drag_origin: Option<(f32, f32)>,
    drag_origin_start: Option<(f32, f32)>,
    pub handles: Arc<OnceLock<SharedHandles>>,
}

impl PinOverlayState {
    pub fn new(
        theme: ThemePreset,
        font: FontPreset,
        dock: PinDock,
        style: PinStyle,
        auto_hide_secs: u64,
        handles: Arc<OnceLock<SharedHandles>>,
    ) -> Self {
        Self {
            theme,
            font,
            stack: Vec::new(),
            next_uid: 1,
            reloading_uids: HashSet::new(),
            dock,
            style,
            drag_target_dock: None,
            dock_snap_gen: 0,
            drag_tilt: 0.0,
            drag_lag: [0.0, 0.0],
            pinned_hold: false,
            expanded: false,
            auto_hide_secs,
            auto_hide_gen: 0,
            zoom: 1.0,
            ghost_dim: false,
            hovered: false,
            copied_flash: false,
            drag_origin: None,
            drag_origin_start: None,
            handles,
        }
    }

    /// Active top card in the floating stack.
    pub fn top(&self) -> Option<&PinnedCard> {
        self.stack.last()
    }

    /// Computes a neat, compact inner screenshot size in logical points for `dims`.
    pub fn initial_card_size(dims: (u32, u32)) -> (f32, f32) {
        let w = dims.0.max(1) as f32;
        let h = dims.1.max(1) as f32;
        let logical_w = (w * 0.5).max(176.0);
        let logical_h = (h * 0.5).max(100.0);
        let max_w = 252.0_f32;
        let max_h = 168.0_f32;
        let scale = (max_w / logical_w).min(max_h / logical_h).min(1.0);
        let cw = (logical_w * scale).round().clamp(176.0, max_w);
        let ch = (logical_h * scale).round().clamp(100.0, max_h);
        (cw, ch)
    }

    /// Outer dimensions of the floating preview window (edge-to-edge in `Clean`, with header + bezel in `Framed`).
    pub fn box_size(&self) -> (f32, f32) {
        let base = self.top().map(|c| c.base_size).unwrap_or((232.0, 146.0));
        let max_w = 640.0_f32;
        let max_h = 440.0_f32;
        let raw_w = (base.0 * self.zoom).round();
        let raw_h = (base.1 * self.zoom).round();
        let cap = (max_w / raw_w.max(1.0)).min(max_h / raw_h.max(1.0)).min(1.0);
        let inner_w = (raw_w * cap).clamp(172.0, max_w);
        let inner_h = (raw_h * cap).clamp(96.0, max_h);
        let tray_h = if self.expanded && self.stack.len() > 1 {
            SPLIT_TRAY_H
        } else {
            0.0
        };
        match self.style {
            PinStyle::Clean => (inner_w, inner_h + tray_h),
            PinStyle::Framed => (
                inner_w + BOX_BEZEL * 2.0,
                BOX_HEADER_H + inner_h + BOX_BEZEL * 2.0 + tray_h,
            ),
        }
    }

    pub fn canvas_size(&self) -> (f32, f32) {
        let (bw, bh) = self.box_size();
        (bw + PIN_STACK_PAD_X * 2.0, bh + PIN_STACK_PAD_Y * 2.0)
    }

    pub fn docked_placement(dock: PinDock) -> OverlayPlacement {
        dock_placement(dock)
    }

    /// Evicts GPU textures from cards deeper than the active cache window so even 100+ stacked
    /// screenshots use constant, minimal VRAM.
    fn prune_hidden_textures(&mut self) {
        let keep = if self.expanded { 16 } else { PIN_GPU_CACHE_DEPTH };
        let keep_from = self.stack.len().saturating_sub(keep);
        for card in &mut self.stack[..keep_from] {
            card.pixels = None;
        }
    }

    /// Lazily reloads any visible card whose GPU texture was evicted while buried deep in the stack.
    fn ensure_visible_textures(&mut self) {
        let total = self.stack.len();
        if total == 0 {
            return;
        }
        let window = if self.expanded { 16 } else { PIN_VISIBLE_DEPTH };
        let start = total.saturating_sub(window);
        let mut to_load = Vec::new();
        for card in &self.stack[start..total] {
            if card.pixels.is_none()
                && !card.image_path.is_empty()
                && self.reloading_uids.insert(card.uid)
            {
                to_load.push((card.uid, card.image_path.clone()));
            }
        }
        if to_load.is_empty() {
            return;
        }
        let handles = self.handles.clone();
        std::thread::spawn(move || {
            let mut loaded = Vec::with_capacity(to_load.len());
            for (uid, path) in to_load {
                let px = RgbaBuffer::from_png_file(Path::new(&path)).ok().map(|buf| {
                    let scaled = if buf.width > PIN_TEX_MAX_W || buf.height > PIN_TEX_MAX_H {
                        buf.thumbnail(PIN_TEX_MAX_W, PIN_TEX_MAX_H)
                    } else {
                        buf
                    };
                    let p = Pixels::new();
                    p.set(scaled.width, scaled.height, scaled.data);
                    p
                });
                loaded.push((uid, px));
            }
            if let Some(h) = handles.get() {
                h.pin.update(move |pin, _| {
                    for (uid, px_opt) in loaded {
                        pin.reloading_uids.remove(&uid);
                        if let Some(px) = px_opt
                            && let Some(card) = pin.stack.iter_mut().find(|c| c.uid == uid)
                        {
                            card.pixels = Some(px);
                        }
                    }
                });
            }
        });
    }

    /// Pushes a capture onto the top of the floating stack, deduplicating by `item_id` or `path`.
    /// When `engage_hold` is `true`, locks the Pin Hold state on; otherwise preserves any existing hold.
    pub fn push_capture_with_hold(
        &mut self,
        item_id: Option<u64>,
        image_path: String,
        pixels: Pixels,
        source_dims: (u32, u32),
        engage_hold: bool,
        auto_hide_secs: u64,
    ) {
        self.stack.retain(|c| {
            let same_id = item_id.is_some() && c.item_id == item_id;
            let same_path = !image_path.is_empty() && c.image_path == image_path;
            !(same_id || same_path)
        });
        let uid = self.next_uid;
        self.next_uid = self.next_uid.wrapping_add(1).max(1);
        let base_size = Self::initial_card_size(source_dims);
        self.stack.push(PinnedCard {
            uid,
            item_id,
            image_path,
            pixels: Some(pixels),
            base_size,
        });
        self.prune_hidden_textures();
        self.auto_hide_secs = auto_hide_secs;
        if engage_hold {
            self.pinned_hold = true;
        }
        self.ghost_dim = false;
        self.copied_flash = false;
        self.drag_origin = None;
        self.drag_origin_start = None;
        self.drag_target_dock = None;
        self.drag_tilt = 0.0;
        self.drag_lag = [0.0, 0.0];
        self.sync_overlay_geometry();
        self.schedule_auto_hide(auto_hide_secs);
    }

    /// Convenience wrapper for explicit Pin actions (engages Pin Hold).
    pub fn push_capture(
        &mut self,
        item_id: Option<u64>,
        image_path: String,
        pixels: Pixels,
        source_dims: (u32, u32),
    ) {
        let secs = self.auto_hide_secs;
        self.push_capture_with_hold(item_id, image_path, pixels, source_dims, true, secs);
    }

    /// Schedules an auto-hide when unpinned; pauses cleanly while hovered or dragging.
    pub fn schedule_auto_hide(&mut self, secs: u64) {
        self.auto_hide_gen = self.auto_hide_gen.wrapping_add(1);
        if self.pinned_hold || secs == 0 {
            return;
        }
        let token = self.auto_hide_gen;
        let handles = self.handles.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(secs));
            if let Some(h) = handles.get() {
                h.pin.update(move |pin, _| {
                    if pin.auto_hide_gen == token
                        && !pin.pinned_hold
                        && !pin.hovered
                        && pin.drag_origin.is_none()
                    {
                        pin.stack.clear();
                        pin.reloading_uids.clear();
                        pin.copied_flash = false;
                        if let Some(handles) = pin.handles.get() {
                            handles.pin.release_keys();
                            handles.pin.fade_out(Duration::from_millis(140));
                        }
                    }
                });
            }
        });
    }

    /// Toggles Pin Hold (`📌`): locks the floating stack in place indefinitely or resumes auto-hide.
    pub fn toggle_pinned_hold(&mut self, tx: &mut Tx) {
        self.pinned_hold = !self.pinned_hold;
        if self.pinned_hold {
            self.auto_hide_gen = self.auto_hide_gen.wrapping_add(1);
            trigger(tx, TactileCue::Thock);
        } else {
            trigger(tx, TactileCue::Tick);
            let secs = self.auto_hide_secs;
            self.schedule_auto_hide(secs);
        }
    }

    /// Splits or collapses the stack picker tray so you can visually choose or drag out any item.
    pub fn toggle_expanded(&mut self, tx: &mut Tx) {
        if self.stack.len() <= 1 {
            self.expanded = false;
            return;
        }
        self.expanded = !self.expanded;
        if self.expanded {
            self.ensure_visible_textures();
        } else {
            self.prune_hidden_textures();
        }
        self.sync_overlay_geometry();
        trigger(tx, TactileCue::Thock);
    }

    /// Promotes a specific card by `uid` straight to the front of the stack.
    pub fn select_uid(&mut self, uid: u64, tx: &mut Tx) {
        let Some(pos) = self.stack.iter().position(|c| c.uid == uid) else {
            return;
        };
        if pos + 1 == self.stack.len() {
            return;
        }
        let card = self.stack.remove(pos);
        self.stack.push(card);
        self.copied_flash = false;
        self.prune_hidden_textures();
        self.ensure_visible_textures();
        self.sync_overlay_geometry();
        trigger(tx, TactileCue::Thock);
    }

    /// Removes a specific card by `uid` from anywhere in the stack.
    pub fn remove_uid(&mut self, uid: u64, tx: &mut Tx) {
        let Some(pos) = self.stack.iter().position(|c| c.uid == uid) else {
            return;
        };
        self.stack.remove(pos);
        self.reloading_uids.remove(&uid);
        self.copied_flash = false;
        if self.stack.is_empty() {
            self.dismiss_all(tx);
        } else {
            if self.stack.len() <= 1 {
                self.expanded = false;
            }
            self.ensure_visible_textures();
            self.sync_overlay_geometry();
            trigger(tx, TactileCue::Tick);
        }
    }

    /// Cycles the top card to the bottom of the stack so the next card behind rises to the top.
    pub fn cycle_next(&mut self, tx: &mut Tx) {
        if self.stack.len() <= 1 {
            return;
        }
        if let Some(top) = self.stack.pop() {
            self.stack.insert(0, top);
        }
        self.copied_flash = false;
        self.prune_hidden_textures();
        self.ensure_visible_textures();
        self.sync_overlay_geometry();
        trigger(tx, TactileCue::Thock);
    }

    /// Brings the oldest card at the bottom of the stack to the top.
    pub fn cycle_prev(&mut self, tx: &mut Tx) {
        if self.stack.len() <= 1 {
            return;
        }
        let bottom = self.stack.remove(0);
        self.stack.push(bottom);
        self.copied_flash = false;
        self.prune_hidden_textures();
        self.ensure_visible_textures();
        self.sync_overlay_geometry();
        trigger(tx, TactileCue::Thock);
    }

    /// Removes only the top card from the stack; dismisses the overlay when the last card is removed.
    pub fn pop_top(&mut self, tx: &mut Tx) {
        if self.stack.pop().is_none() {
            self.dismiss_all(tx);
            return;
        }
        self.copied_flash = false;
        if self.stack.is_empty() {
            self.dismiss_all(tx);
        } else {
            if self.stack.len() <= 1 {
                self.expanded = false;
            }
            self.ensure_visible_textures();
            self.sync_overlay_geometry();
            trigger(tx, TactileCue::Tick);
        }
    }

    /// Clears every capture in the stack and hides the overlay.
    pub fn dismiss_all(&mut self, tx: &mut Tx) {
        self.stack.clear();
        self.reloading_uids.clear();
        self.pinned_hold = false;
        self.expanded = false;
        self.auto_hide_gen = self.auto_hide_gen.wrapping_add(1);
        self.hovered = false;
        self.copied_flash = false;
        self.drag_origin = None;
        self.drag_origin_start = None;
        self.drag_target_dock = None;
        self.drag_tilt = 0.0;
        self.drag_lag = [0.0, 0.0];
        trigger(tx, TactileCue::Tick);
        if let Some(h) = self.handles.get() {
            h.pin.release_keys();
            h.pin.fade_out(Duration::from_millis(120));
        }
    }

    /// Returns `(local_pointer_in_display, display_logical_size)` for whichever monitor currently
    /// contains `screen_px`, so dragging across screens resolves dock zones on the target monitor.
    fn target_display_for_screen_px(
        &self,
        screen_px: Option<(i32, i32)>,
    ) -> (Option<(f32, f32)>, (f32, f32)) {
        let displays = rune::displays();
        if let Some((sx, sy)) = screen_px {
            if let Some(d) = displays.iter().find(|d| {
                sx >= d.position.0
                    && sx < d.position.0 + d.size.0 as i32
                    && sy >= d.position.1
                    && sy < d.position.1 + d.size.1 as i32
            }) {
                let scale = (d.scale as f32).max(1.0);
                let local = (
                    (sx - d.position.0) as f32 / scale,
                    (sy - d.position.1) as f32 / scale,
                );
                let size = (d.size.0 as f32 / scale, d.size.1 as f32 / scale);
                return (Some(local), size);
            }
        }
        let fallback = self
            .handles
            .get()
            .map(|h| h.primary_logical)
            .unwrap_or((1440.0, 900.0));
        (None, fallback)
    }

    fn current_origin(&self, screen_px: Option<(i32, i32)>) -> (f32, f32) {
        if let Some(pos) = self.drag_origin {
            return pos;
        }
        let (_, size) = self.target_display_for_screen_px(screen_px);
        dock_origin_for(self.dock, size, self.canvas_size())
    }

    pub fn sync_overlay_geometry(&self) {
        let Some(h) = self.handles.get() else { return };
        let (canvas_w, canvas_h) = self.canvas_size();
        h.pin.resize((canvas_w, canvas_h));
        match self.drag_origin {
            Some((x, y)) => {
                h.pin.set_placement(Some(OverlayPlacement::Rect {
                    x,
                    y,
                    width: canvas_w,
                    height: canvas_h,
                }));
            }
            None => {
                h.pin.set_placement(Some(dock_placement(self.dock)));
            }
        }
    }

    pub fn set_dock(&mut self, dock: PinDock, tx: &mut Tx) {
        self.dock = dock;
        self.dock_snap_gen = self.dock_snap_gen.wrapping_add(1);
        self.drag_origin = None;
        self.drag_origin_start = None;
        self.drag_target_dock = None;
        self.drag_tilt = 0.0;
        self.drag_lag = [0.0, 0.0];
        self.sync_overlay_geometry();
        if let Some(h) = self.handles.get() {
            h.inbox.update(move |st, _| {
                if st.store.pin_dock != dock {
                    st.store.pin_dock = dock;
                    save_store_async(&st.store);
                }
            });
        }
        trigger(tx, TactileCue::Thock);
    }

    pub fn set_zoom(&mut self, next_zoom: f32, tx: &mut Tx) {
        let prev = self.zoom;
        let clamped = next_zoom.clamp(PIN_MIN_ZOOM, PIN_MAX_ZOOM);
        let crossed_unity = (prev < 1.0 && clamped >= 1.0) || (prev > 1.0 && clamped <= 1.0);
        self.zoom = if crossed_unity && (clamped - 1.0).abs() < 0.05 {
            1.0
        } else {
            clamped
        };
        if (self.zoom - prev).abs() > 0.001 {
            self.sync_overlay_geometry();
            if crossed_unity {
                haptic(tx, Haptic::Selection);
            }
        }
    }

    pub fn toggle_ghost(&mut self, tx: &mut Tx) {
        self.ghost_dim = !self.ghost_dim;
        trigger(tx, TactileCue::Tick);
    }

    pub fn reset_view(&mut self, tx: &mut Tx) {
        self.zoom = 1.0;
        self.ghost_dim = false;
        self.drag_origin = None;
        self.drag_origin_start = None;
        self.drag_target_dock = None;
        self.drag_tilt = 0.0;
        self.drag_lag = [0.0, 0.0];
        self.sync_overlay_geometry();
        trigger(tx, TactileCue::Pin);
    }
}

pub fn pin_on_key(s: &mut PinOverlayState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Escape | Key::Command('w') => {
            s.pop_top(tx);
            true
        }
        Key::Right | Key::Tab => {
            s.cycle_next(tx);
            true
        }
        Key::Left => {
            s.cycle_prev(tx);
            true
        }
        Key::Text(t) if t == "]" => {
            s.cycle_next(tx);
            true
        }
        Key::Text(t) if t == "[" => {
            s.cycle_prev(tx);
            true
        }
        Key::Text(t) if t.eq_ignore_ascii_case("p") => {
            s.toggle_pinned_hold(tx);
            true
        }
        Key::Text(t) if t == " " || t.eq_ignore_ascii_case("e") => {
            s.toggle_expanded(tx);
            true
        }
        Key::Text(t) if t == "+" || t == "=" => {
            s.set_zoom(s.zoom + 0.15, tx);
            trigger(tx, TactileCue::Tick);
            true
        }
        Key::Text(t) if t == "-" => {
            s.set_zoom(s.zoom - 0.15, tx);
            trigger(tx, TactileCue::Tick);
            true
        }
        Key::Text(t) if t == "0" => {
            s.reset_view(tx);
            true
        }
        Key::Command('c') => {
            copy_pin_image(s, tx);
            true
        }
        Key::Text(t) if t.eq_ignore_ascii_case("a") => {
            if let Some(id) = s.top().and_then(|c| c.item_id) {
                trigger(tx, TactileCue::Tick);
                open_annotate_for_id(&s.handles, id);
            }
            true
        }
        _ => false,
    }
}

/// Depth-specific offset `(dx, dy)`, rotation (radians), scale, and scrim alpha for a box in the stack.
fn stack_box_pose(
    depth: usize,
    dock: PinDock,
    hovered: bool,
    dragging: bool,
    drag_tilt: f32,
    drag_lag: [f32; 2],
) -> (f32, f32, f32, f32, f32) {
    if depth == 0 {
        let lift_y = if dragging {
            -4.0
        } else if hovered {
            -2.0
        } else {
            0.0
        };
        let scale = if dragging { 1.028 } else { 1.0 };
        return (0.0, lift_y, drag_tilt, scale, 0.0);
    }
    let d = depth as f32;
    let fan = if dragging {
        1.15
    } else if hovered {
        1.32
    } else {
        1.0
    };
    let (dir_x, dir_y) = dock_fan_dir(dock);

    let (base_dx, base_dy, deg) = if dir_x == 0.0 {
        // Top Middle: clean downward neat stack with subtle alternating tilt.
        let sign = if depth % 2 == 1 { -1.0 } else { 1.0 };
        (sign * (4.0 + d * 2.5) * fan, (7.0 * d) * fan, sign * (1.4 + d * 0.7) * fan)
    } else {
        // 4 Corners: fan cleanly inward away from the corner edges.
        let tilt_sign = if depth % 2 == 1 { dir_x } else { -dir_x * 0.65 };
        (
            dir_x * (7.5 * d) * fan,
            dir_y * (6.5 * d) * fan,
            tilt_sign * (1.6 + d * 0.7) * fan,
        )
    };
    // Back cards trail physically behind the top box while dragging.
    let dx = base_dx + drag_lag[0] * d * 0.75;
    let dy = base_dy + drag_lag[1] * d * 0.75;
    let rot = deg.to_radians() + drag_tilt * (1.0 + 0.22 * d);
    let scale = (1.0 - 0.036 * d).max(0.86);
    let scrim = (0.18 * d).min(0.48);
    (dx, dy, rot, scale, scrim)
}

/// Compact 5-zone dock selector (4 corners + Top Middle).
fn dock_picker_strip(active: PinDock, preview: Option<PinDock>, p: &crate::ui::theme::Palette) -> El {
    let highlight = preview.unwrap_or(active);
    let mut strip = row()
        .key("pin-dock-strip")
        .h(20.0)
        .px(3.0)
        .gap(3.0)
        .center_y()
        .radius(4.5)
        .fill(Color::WHITE.alpha(0.05))
        .border(1.0, Color::WHITE.alpha(0.08));

    for dock in PinDock::ALL {
        let is_on = dock == highlight;
        let (dot_x, dot_y) = match dock {
            PinDock::TopLeft => (1.5, 1.5),
            PinDock::BelowNotch => (4.5, 1.5),
            PinDock::TopRight => (7.5, 1.5),
            PinDock::BottomLeft => (1.5, 6.5),
            PinDock::BottomRight => (7.5, 6.5),
        };
        let glyph = el()
            .size(12.0, 10.0)
            .radius(2.2)
            .fill(if is_on {
                p.accent.alpha(0.20)
            } else {
                Color::WHITE.alpha(0.04)
            })
            .border(
                1.0,
                if is_on {
                    p.accent.alpha(0.80)
                } else {
                    Color::WHITE.alpha(0.20)
                },
            )
            .child(
                el().absolute(dot_x, dot_y)
                    .size(3.0, 2.2)
                    .radius(1.0)
                    .fill(if is_on { p.accent } else { p.text_muted }),
            );

        strip = strip.child(
            row()
                .key(format!("pin-dock-{dock:?}"))
                .hit()
                .role("button")
                .label(format!("Dock to {}", dock.label()))
                .size(16.0, 16.0)
                .center()
                .radius(3.5)
                .hover(p.surface_hover)
                .press_scale(0.92)
                .on_press(move |s: &mut PinOverlayState, tx: &mut Tx| {
                    s.set_dock(dock, tx);
                })
                .child(glyph),
        );
    }

    strip
}

pub fn pin_card_content(s: &PinOverlayState, force_chrome: bool) -> El {
    let p = ThemePreset::Charcoal.palette();
    let ty = TypeScale::for_font(s.font);
    let (bw, bh) = s.box_size();
    let (canvas_w, canvas_h) = s.canvas_size();
    let opacity = if s.ghost_dim { 0.58 } else { 1.0 };
    let dragging = s.drag_origin.is_some();
    let show_chrome = force_chrome || s.hovered || dragging || s.expanded || s.copied_flash;
    let is_clean = s.style == PinStyle::Clean;
    let total = s.stack.len();

    let mut stage = el()
        .key("pin-stack-stage")
        .hit()
        .size(canvas_w, canvas_h)
        .on_hover_change(|s: &mut PinOverlayState, hovered: bool, _| {
            s.hovered = hovered;
            if !hovered && !s.pinned_hold && s.drag_origin.is_none() && s.auto_hide_secs > 0 {
                let secs = s.auto_hide_secs.min(3);
                s.schedule_auto_hide(secs);
            }
        })
        .on_magnify(|s: &mut PinOverlayState, ev: MagnifyEvent, tx: &mut Tx| {
            if ev.delta.abs() > 0.0005 {
                s.set_zoom(s.zoom * (1.0 + ev.delta), tx);
            }
            true
        })
        .on_smart_magnify(|s: &mut PinOverlayState, _, _, tx: &mut Tx| {
            s.reset_view(tx);
            true
        });

    if total == 0 {
        return stage;
    }

    let visible_count = total.min(PIN_VISIBLE_DEPTH);
    let start_idx = total - visible_count;
    let (fan_x, fan_y) = dock_fan_dir(s.dock);
    let enter_dx = -fan_x * 12.0;
    let enter_dy = if fan_y < 0.0 { 12.0 } else { -12.0 };
    let box_enter = Transition::opacity()
        .combined(Transition::scale(0.91))
        .combined(Transition::offset(enter_dx, enter_dy))
        .combined(Transition::blur(5.0))
        .springs(SpringPair::new(
            Spring::new(0.32, 0.20),
            Spring::new(0.18, 0.0),
        ));
    let drag_spring = Spring::new(0.22, 0.20);

    // Render back-to-front so depth 0 (top box) always paints cleanly in front.
    for idx in start_idx..total {
        let depth = (total - 1) - idx;
        let card = &s.stack[idx];
        let (dx, dy, rot, scale, scrim) =
            stack_box_pose(depth, s.dock, s.hovered, dragging, s.drag_tilt, s.drag_lag);
        let x = PIN_STACK_PAD_X + dx;
        let y = PIN_STACK_PAD_Y + dy;

        if depth > 0 {
            let back_opacity = (opacity * (1.0 - 0.12 * depth as f32)).max(0.42);
            let inner_radius = if is_clean { R_FRAME } else { R_CARD - 2.0 };
            let mut back_inner = el()
                .w_full()
                .grow(1.0)
                .radius(inner_radius)
                .continuous_corners()
                .clip_rounded(inner_radius)
                .fill(Color::srgb_u8(16, 18, 22));
            if let Some(px) = &card.pixels {
                back_inner = back_inner.child(
                    el().w_full()
                        .h_full()
                        .pixels_fit(px, SurfaceFit::Fill),
                );
            }
            back_inner = back_inner.child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .fill(Color::BLACK.alpha(scrim)),
            );

            let mut back_box = col()
                .key(format!("pin-card-{}-{}", card.uid, s.dock_snap_gen))
                .hit()
                .role("button")
                .label("Bring capture forward")
                .absolute(x, y)
                .size(bw, bh)
                .radius(R_FRAME)
                .continuous_corners()
                .clip_rounded(R_FRAME)
                .scale(scale)
                .scale_motion(drag_spring)
                .rotate(rot)
                .rotate_motion(drag_spring)
                .motion(SPRING_SNAPPY)
                .opacity(back_opacity)
                .fill(p.panel_top)
                .gradient(p.panel_top, p.panel_bot)
                .border_gradient(1.0, p.border_top.alpha(0.75), p.border_bot)
                .box_shadow(Shadow::core_animation(0.0, 6.0, 16.0, Color::BLACK.alpha(0.38)))
                .cursor(Cursor::Pointer)
                .transition(box_enter.clone())
                .on_press(|s: &mut PinOverlayState, tx: &mut Tx| s.cycle_next(tx));
            if !is_clean {
                back_box = back_box.px(BOX_BEZEL).py(BOX_BEZEL);
            }
            let back_box = back_box.child(back_inner);

            stage = stage.child(back_box);
            continue;
        }

        // Top active neat box (depth == 0)
        let active_item_id = card.item_id;
        let header_label = s
            .drag_target_dock
            .map(|d| format!("→ {}", d.short_label()))
            .unwrap_or_else(|| {
                if s.copied_flash {
                    "Copied".to_owned()
                } else if s.pinned_hold {
                    "Pinned".to_owned()
                } else {
                    s.dock.short_label().to_owned()
                }
            });

        let pin_hold_btn = row()
            .key("pin-hold-toggle")
            .hit()
            .role("button")
            .label(if s.pinned_hold {
                "Pinned in place (click to unpin)"
            } else {
                "Pin here to hold on screen"
            })
            .size(20.0, 20.0)
            .center()
            .radius(4.5)
            .fill(if s.pinned_hold {
                p.accent.alpha(0.22)
            } else {
                Color::WHITE.alpha(0.05)
            })
            .border(
                1.0,
                if s.pinned_hold {
                    p.accent.alpha(0.70)
                } else {
                    Color::WHITE.alpha(0.10)
                },
            )
            .hover(p.surface_hover)
            .press_scale(0.92)
            .on_press(|s: &mut PinOverlayState, tx: &mut Tx| s.toggle_pinned_hold(tx))
            .child(icon_pin(
                11.0,
                if s.pinned_hold { p.accent } else { p.text_secondary },
            ));

        let drag_handle = row()
            .key("pin-move-handle")
            .hit()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .h(20.0)
            .px(4.0)
            .gap(4.0)
            .center_y()
            .radius(4.5)
            .cursor(if dragging {
                Cursor::Grabbing
            } else {
                Cursor::Grab
            })
            .on_drag(|s: &mut PinOverlayState, d, tx| {
                tx.instant();
                match d.phase {
                    Phase::Down => {
                        if let Some(h) = s.handles.get() {
                            h.pin.set_follow_pointer(false);
                        }
                        s.drag_origin_start = Some(s.current_origin(d.screen_point()));
                        s.drag_target_dock = Some(s.dock);
                        s.drag_tilt = 0.0;
                        s.drag_lag = [0.0, 0.0];
                    }
                    Phase::Move => {
                        if let Some((ox, oy)) = s.drag_origin_start {
                            let (canvas_w, canvas_h) = s.canvas_size();
                            // Unclamped so you can push the box freely across monitor borders.
                            let nx = ox + d.dx;
                            let ny = oy + d.dy;
                            s.drag_origin = Some((nx, ny));
                            // Physical inertial tilt & stacked-card trailing lag from pointer velocity.
                            let target_tilt = (d.velocity[0] * 0.00014).clamp(-0.115, 0.115);
                            s.drag_tilt = s.drag_tilt * 0.55 + target_tilt * 0.45;
                            let target_lag_x = (-d.velocity[0] * 0.011).clamp(-14.0, 14.0);
                            let target_lag_y = (-d.velocity[1] * 0.011).clamp(-10.0, 10.0);
                            s.drag_lag = [
                                s.drag_lag[0] * 0.55 + target_lag_x * 0.45,
                                s.drag_lag[1] * 0.55 + target_lag_y * 0.45,
                            ];

                            let (local_pt, (dw, dh)) =
                                s.target_display_for_screen_px(d.screen_point());
                            let center = local_pt
                                .unwrap_or((nx + canvas_w * 0.5, ny + canvas_h * 0.5));
                            let next_target = nearest_dock_for(center, (dw, dh));
                            if s.drag_target_dock != Some(next_target) {
                                s.drag_target_dock = Some(next_target);
                                haptic(tx, Haptic::Selection);
                            }
                            s.sync_overlay_geometry();
                        }
                    }
                    Phase::Up => {
                        let target = if d.cancelled() {
                            s.dock
                        } else {
                            s.drag_target_dock.unwrap_or(s.dock)
                        };
                        s.drag_origin_start = None;
                        s.set_dock(target, tx);
                        if let Some(h) = s.handles.get() {
                            h.pin.set_follow_pointer(true);
                            h.pin.refollow_pointer();
                        }
                    }
                }
            })
            .child(
                text(header_label)
                    .font(ty.mono)
                    .color(if s.copied_flash || s.drag_target_dock.is_some() || s.pinned_hold {
                        p.accent
                    } else {
                        p.text_secondary
                    })
                    .truncate(),
            );

        let mut header = row()
            .key("pin-box-header")
            .w_full()
            .h(if is_clean { 26.0 } else { BOX_HEADER_H })
            .px(if is_clean { 4.0 } else { 5.0 })
            .gap(2.0)
            .center_y()
            .child(pin_hold_btn)
            .child(drag_handle);

        if total > 1 {
            header = header.child(
                row()
                    .key("pin-stack-badge")
                    .hit()
                    .role("button")
                    .label(if s.expanded {
                        "Collapse stack picker"
                    } else {
                        "Split stack to choose or drag any capture"
                    })
                    .h(19.0)
                    .px(5.0)
                    .gap(2.0)
                    .center()
                    .radius(4.5)
                    .fill(if s.expanded {
                        p.accent.alpha(0.22)
                    } else {
                        Color::WHITE.alpha(0.06)
                    })
                    .border(
                        1.0,
                        if s.expanded {
                            p.accent.alpha(0.65)
                        } else {
                            Color::WHITE.alpha(0.10)
                        },
                    )
                    .hover(p.surface_hover)
                    .press_scale(0.94)
                    .on_press(|s: &mut PinOverlayState, tx: &mut Tx| s.toggle_expanded(tx))
                    .child(
                        text(if s.expanded {
                            format!("{total} ▴")
                        } else {
                            format!("1/{total} ▾")
                        })
                        .font(ty.mono)
                        .color(if s.expanded { p.accent } else { p.text }),
                    ),
            );
        }

        header = header
            .child(
                row()
                    .key("pin-opacity-btn")
                    .hit()
                    .role("button")
                    .label("Toggle dim")
                    .size(20.0, 20.0)
                    .center()
                    .radius(4.5)
                    .hover(p.surface_hover)
                    .press_scale(0.94)
                    .on_press(|s: &mut PinOverlayState, tx: &mut Tx| s.toggle_ghost(tx))
                    .child(icon_opacity(
                        11.0,
                        if s.ghost_dim { p.accent } else { p.text_secondary },
                    )),
            )
            .child(
                row()
                    .key("pin-copy-btn")
                    .hit()
                    .role("button")
                    .label("Copy image")
                    .size(20.0, 20.0)
                    .center()
                    .radius(4.5)
                    .hover(p.surface_hover)
                    .press_scale(0.94)
                    .on_press(|s: &mut PinOverlayState, tx: &mut Tx| copy_pin_image(s, tx))
                    .child(icon_copy(
                        11.0,
                        if s.copied_flash { p.accent } else { p.text_secondary },
                    )),
            )
            .children(active_item_id.map(|id| {
                row()
                    .key("pin-edit-btn")
                    .hit()
                    .role("button")
                    .label("Annotate image")
                    .size(20.0, 20.0)
                    .center()
                    .radius(4.5)
                    .hover(p.surface_hover)
                    .press_scale(0.94)
                    .on_press(move |s: &mut PinOverlayState, tx: &mut Tx| {
                        trigger(tx, TactileCue::Tick);
                        open_annotate_for_id(&s.handles, id);
                    })
                    .child(icon_pencil(11.0, p.text_secondary))
            }))
            .child(
                row()
                    .key("pin-close-btn")
                    .hit()
                    .role("button")
                    .label(if total > 1 {
                        "Dismiss top capture"
                    } else {
                        "Dismiss capture"
                    })
                    .size(20.0, 20.0)
                    .center()
                    .radius(4.5)
                    .hover(p.surface_hover)
                    .press_scale(0.94)
                    .on_press(|s: &mut PinOverlayState, tx: &mut Tx| s.pop_top(tx))
                    .child(icon_close(10.0, p.text_muted)),
            );

        // Framed screenshot viewport: grabbing the image drags the PNG straight into any app.
        let mut viewport = el()
            .key("pin-image-viewport")
            .w_full()
            .grow(1.0)
            .fill(Color::srgb_u8(12, 13, 16));
        if !is_clean {
            viewport = viewport
                .radius(R_CARD - 2.0)
                .continuous_corners()
                .clip_rounded(R_CARD - 2.0)
                .border(1.0, Color::WHITE.alpha(0.08));
        }

        let mut drag_surface = el()
            .key("pin-image-drag-surface")
            .hit()
            .w_full()
            .h_full()
            .cursor(Cursor::Grab)
            .drag_out(|s: &PinOverlayState| {
                s.top()
                    .filter(|c| !c.image_path.is_empty())
                    .map(|c| DragItem::new().file(&c.image_path))
            });
        if let Some(px) = &card.pixels {
            drag_surface = drag_surface.pixels_fit(px, SurfaceFit::Fill);
        }
        viewport = viewport.child(drag_surface);

        let mut header_slot = Some(header);

        // In Clean variant, all top controls float cleanly over the image ONLY on hover/drag/expanded.
        if is_clean && show_chrome {
            let floating_header = row()
                .key("pin-chrome-top")
                .hit()
                .pin(Some(6.0), Some(6.0), Some(6.0), None)
                .h(26.0)
                .px(2.0)
                .center_y()
                .radius(R_CTRL)
                .continuous_corners()
                .fill(p.panel_translucent)
                .border(1.0, Color::WHITE.alpha(0.14))
                .box_shadow(Shadow::core_animation(0.0, 4.0, 12.0, Color::BLACK.alpha(0.45)))
                .transition(Transition::opacity().combined(Transition::offset(0.0, -4.0)))
                .children(header_slot.take());
            viewport = viewport.child(floating_header);
        }

        // Hover bottom dock bar (4 corners + Top Middle) + Clear All when stacked.
        if show_chrome {
            let bottom_bar = row()
                .key("pin-chrome-bottom")
                .hit()
                .pin(None, None, Some(6.0), Some(6.0))
                .h(24.0)
                .px(4.0)
                .gap(4.0)
                .center_y()
                .radius(R_CTRL)
                .continuous_corners()
                .fill(p.panel_translucent)
                .border(1.0, Color::WHITE.alpha(0.14))
                .box_shadow(Shadow::core_animation(0.0, 4.0, 10.0, Color::BLACK.alpha(0.42)))
                .transition(Transition::opacity().combined(Transition::offset(0.0, 4.0)))
                .child(dock_picker_strip(s.dock, s.drag_target_dock, &p))
                .children((total > 1).then(|| {
                    row()
                        .key("pin-clear-all-btn")
                        .hit()
                        .role("button")
                        .label("Clear all captures")
                        .h(18.0)
                        .px(5.0)
                        .center()
                        .radius(4.0)
                        .hover(p.surface_hover)
                        .press_scale(0.94)
                        .on_press(|s: &mut PinOverlayState, tx: &mut Tx| s.dismiss_all(tx))
                        .child(text("Clear").font(ty.mono).color(p.text_muted))
                }));
            viewport = viewport.child(bottom_bar);
        }

        let mut box_chassis = col()
            .w_full()
            .h_full()
            .radius(R_FRAME)
            .continuous_corners()
            .clip_rounded(R_FRAME)
            .fill(p.panel_translucent)
            .gradient(p.panel_top.alpha(0.97), p.panel_bot.alpha(0.97))
            .border_gradient(
                1.0,
                if s.pinned_hold {
                    p.accent.alpha(0.70)
                } else if is_clean {
                    Color::WHITE.alpha(0.16)
                } else {
                    p.border_top
                },
                if s.pinned_hold {
                    p.accent.alpha(0.28)
                } else {
                    p.border_bot
                },
            )
            .box_shadow(inset_top_light(p));

        if is_clean {
            box_chassis = box_chassis.child(viewport);
        } else {
            box_chassis = box_chassis
                .children(header_slot.take())
                .child(h_seam(p))
                .child(
                    col()
                        .w_full()
                        .grow(1.0)
                        .px(BOX_BEZEL)
                        .py(BOX_BEZEL)
                        .child(viewport),
                );
        }

        // Split-out stack picker strip: click any thumbnail to bring forward, or drag it straight out!
        if s.expanded && total > 1 {
            let mut tray_row = row().h(SPLIT_TRAY_H - 12.0).px(6.0).gap(6.0).center_y();
            for (rev_idx, item) in s.stack.iter().rev().enumerate() {
                let uid = item.uid;
                let is_active = rev_idx == 0;
                let path = item.image_path.clone();

                let mut thumb_img = el()
                    .key(format!("pin-tray-drag-{uid}"))
                    .hit()
                    .w_full()
                    .h_full()
                    .cursor(Cursor::Grab)
                    .drag_out(move |_: &PinOverlayState| {
                        (!path.is_empty()).then(|| DragItem::new().file(&path))
                    })
                    .on_press(move |s: &mut PinOverlayState, tx: &mut Tx| {
                        s.select_uid(uid, tx);
                    });
                if let Some(px) = &item.pixels {
                    thumb_img = thumb_img.pixels_fit(px, SurfaceFit::Fill);
                }

                let thumb_card = el()
                    .key(format!("pin-tray-card-{uid}"))
                    .size(76.0, 52.0)
                    .radius(6.0)
                    .continuous_corners()
                    .clip_rounded(6.0)
                    .fill(Color::srgb_u8(14, 16, 20))
                    .border(
                        if is_active { 1.5 } else { 1.0 },
                        if is_active {
                            p.accent
                        } else {
                            Color::WHITE.alpha(0.16)
                        },
                    )
                    .press_scale(0.95)
                    .child(thumb_img)
                    .child(
                        row()
                            .pin(Some(4.0), None, None, Some(4.0))
                            .h(14.0)
                            .px(4.0)
                            .center()
                            .radius(3.0)
                            .fill(Color::BLACK.alpha(0.68))
                            .child(
                                text(format!("{}", rev_idx + 1))
                                    .font(ty.mono)
                                    .color(if is_active { p.accent } else { p.text_secondary }),
                            ),
                    )
                    .child(
                        row()
                            .key(format!("pin-tray-rm-{uid}"))
                            .hit()
                            .role("button")
                            .label("Remove capture from stack")
                            .pin(None, Some(3.0), Some(3.0), None)
                            .size(16.0, 16.0)
                            .center()
                            .radius(4.0)
                            .fill(Color::BLACK.alpha(0.68))
                            .hover(Color::srgb_u8(210, 62, 62).alpha(0.85))
                            .press_scale(0.90)
                            .on_press(move |s: &mut PinOverlayState, tx: &mut Tx| {
                                s.remove_uid(uid, tx);
                            })
                            .child(icon_close(8.0, p.text)),
                    );

                tray_row = tray_row.child(thumb_card);
            }

            let tray = col()
                .key("pin-split-tray")
                .w_full()
                .h(SPLIT_TRAY_H)
                .transition(
                    Transition::opacity()
                        .combined(Transition::offset(0.0, -6.0))
                        .springs(SpringPair::new(
                            Spring::new(0.24, 0.14),
                            Spring::new(0.16, 0.0),
                        )),
                )
                .child(h_seam(p))
                .child(
                    row()
                        .w_full()
                        .grow(1.0)
                        .center_y()
                        .scroll_x()
                        .child(tray_row),
                );
            box_chassis = box_chassis.child(tray);
        }

        let top_box = el()
            .key(format!("pin-card-{}-{}", card.uid, s.dock_snap_gen))
            .hit()
            .absolute(x, y)
            .size(bw, bh)
            .radius(R_FRAME)
            .continuous_corners()
            .scale(scale)
            .scale_motion(drag_spring)
            .rotate(rot)
            .rotate_motion(drag_spring)
            .motion(SPRING_SNAPPY)
            .opacity(opacity)
            .box_shadow(chassis_shadow_contact(p))
            .box_shadow(chassis_shadow_ambient(p))
            .system_material(SystemMaterial::Popover)
            .transition(box_enter.clone())
            .child(box_chassis);

        stage = stage.child(top_box);
    }

    stage
}

pub fn pin_overlay_view(s: &PinOverlayState, _cx: &mut Cx<PinOverlayState>) -> El {
    if s.stack.is_empty() {
        return el().key("pin-empty").w_full().h_full();
    }
    col()
        .key("pin-canvas")
        .w_full()
        .h_full()
        .center()
        .child(pin_card_content(s, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_pixels() -> Pixels {
        let px = Pixels::new();
        px.set(2, 2, vec![255u8; 16]);
        px
    }

    #[test]
    fn initial_card_size_clamps_and_preserves_aspect() {
        let (w, h) = PinOverlayState::initial_card_size((1920, 1080));
        assert!(w <= 252.0 && w >= 176.0);
        assert!(h <= 168.0 && h >= 100.0);
        let ratio = w / h;
        assert!((ratio - 16.0 / 9.0).abs() < 0.06);
    }

    #[test]
    fn nearest_dock_maps_four_corners_and_top_middle() {
        let disp = (1440.0, 900.0);
        assert_eq!(nearest_dock_for((120.0, 100.0), disp), PinDock::TopLeft);
        assert_eq!(nearest_dock_for((720.0, 100.0), disp), PinDock::BelowNotch);
        assert_eq!(nearest_dock_for((1320.0, 100.0), disp), PinDock::TopRight);
        assert_eq!(nearest_dock_for((140.0, 800.0), disp), PinDock::BottomLeft);
        assert_eq!(nearest_dock_for((1300.0, 800.0), disp), PinDock::BottomRight);
    }

    #[test]
    fn unlimited_stack_bounds_live_gpu_textures_and_builds_box() {
        let handles = Arc::new(OnceLock::new());
        let mut st = PinOverlayState::new(
            ThemePreset::Charcoal,
            FontPreset::GeistSf,
            PinDock::TopLeft,
            PinStyle::Clean,
            5,
            handles,
        );

        for i in 1..=40u64 {
            st.push_capture_with_hold(
                Some(i),
                format!("/tmp/{i}.png"),
                dummy_pixels(),
                (800, 500),
                false,
                5,
            );
        }
        assert_eq!(st.stack.len(), 40);
        let resident = st.stack.iter().filter(|c| c.pixels.is_some()).count();
        assert_eq!(resident, PIN_GPU_CACHE_DEPTH);
        assert_eq!(st.top().and_then(|c| c.item_id), Some(40));

        // Re-pinning an existing item promotes it to the top without duplicating.
        st.push_capture(Some(1), "/tmp/1.png".into(), dummy_pixels(), (800, 500));
        assert_eq!(st.stack.len(), 40);
        assert_eq!(st.top().and_then(|c| c.item_id), Some(1));
        assert!(st.pinned_hold);

        // Exercise the full view tree builder (resting, hovered, inertial drag, and split tray).
        let _resting = pin_card_content(&st, false);
        st.hovered = true;
        st.drag_tilt = 0.06;
        st.drag_lag = [-8.0, 4.0];
        let _hovered = pin_card_content(&st, true);
        st.expanded = true;
        let _expanded = pin_card_content(&st, true);
    }
}
