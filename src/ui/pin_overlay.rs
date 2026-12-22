//! Experimental: Notch-docked Pinned Snap reference overlay for Blurb.
//!
//! Disabled by default (opt-in under **Settings → General → Experimental**).
//! Pins a screenshot cleanly docked right below the MacBook notch / menu bar at 100% crisp
//! opacity:
//! - Stays anchored neatly under the notch; drag the image or bar to reposition anywhere, or
//!   click the pin badge to dock back under the notch.
//! - Explicit `−` / `+` buttons (or trackpad pinch / `+` `-` `0` keys) adjust size cleanly
//!   without accidental scroll-fading.
//! - Explicit opacity toggle (`100%` / `60%`) only dims when you ask for it.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rune::{
    Align, Color, Cursor, Cx, El, Haptic, Key, KeyEvent, MagnifyEvent, OverlayPlacement, Phase,
    Pixels, ScreenEdge, Shadow, SurfaceFit, Transition, Tx, col, el, row, spacer, text,
};

use crate::model::FontPreset;
use crate::sound::{TactileCue, haptic, trigger};
use crate::ui::actions::{SharedHandles, copy_pin_image, open_annotate_for_id};
use crate::ui::icons::{icon_close, icon_copy, icon_opacity, icon_pencil, icon_pin};
use crate::ui::theme::{R_CARD, R_CTRL, SPRING_SNAPPY, ThemePreset, TypeScale};

/// Shadow breathing room around the pinned card inside the transparent overlay canvas.
pub const PIN_SHADOW_PAD: f32 = 16.0;
pub const PIN_MIN_ZOOM: f32 = 0.55;
pub const PIN_MAX_ZOOM: f32 = 2.00;
/// Top clearance below the MacBook camera notch / menu bar when docked.
pub const PIN_NOTCH_MARGIN_TOP: f32 = 42.0;

pub struct PinOverlayState {
    pub theme: ThemePreset,
    pub font: FontPreset,
    pub item_id: Option<u64>,
    pub image_path: Option<String>,
    pub pixels: Option<Pixels>,
    pub source_dims: (u32, u32),
    /// Natural logical display size of the card at `zoom == 1.0`.
    pub base_size: (f32, f32),
    pub zoom: f32,
    pub ghost_dim: bool,
    pub hovered: bool,
    pub copied_flash: bool,
    /// `None` = cleanly docked beneath the top notch; `Some((x, y))` = user-dragged free position.
    pub custom_origin: Option<(f32, f32)>,
    drag_origin_start: Option<(f32, f32)>,
    pub handles: Arc<OnceLock<SharedHandles>>,
}

impl PinOverlayState {
    pub fn new(
        theme: ThemePreset,
        font: FontPreset,
        handles: Arc<OnceLock<SharedHandles>>,
    ) -> Self {
        Self {
            theme,
            font,
            item_id: None,
            image_path: None,
            pixels: None,
            source_dims: (0, 0),
            base_size: (320.0, 200.0),
            zoom: 1.0,
            ghost_dim: false,
            hovered: false,
            copied_flash: false,
            custom_origin: None,
            drag_origin_start: None,
            handles,
        }
    }

    /// Computes a crisp, notch-friendly initial card size in logical points for `dims`.
    pub fn initial_card_size(dims: (u32, u32)) -> (f32, f32) {
        let w = dims.0.max(1) as f32;
        let h = dims.1.max(1) as f32;
        let logical_w = (w * 0.5).max(180.0);
        let logical_h = (h * 0.5).max(110.0);
        let max_w = 380.0_f32;
        let max_h = 260.0_f32;
        let scale = (max_w / logical_w).min(max_h / logical_h).min(1.0);
        let cw = (logical_w * scale).round().clamp(180.0, max_w);
        let ch = (logical_h * scale).round().clamp(110.0, max_h);
        (cw, ch)
    }

    pub fn card_size(&self) -> (f32, f32) {
        let max_w = 820.0_f32;
        let max_h = 600.0_f32;
        let raw_w = (self.base_size.0 * self.zoom).round();
        let raw_h = (self.base_size.1 * self.zoom).round();
        let cap = (max_w / raw_w.max(1.0)).min(max_h / raw_h.max(1.0)).min(1.0);
        let cw = (raw_w * cap).clamp(160.0, max_w);
        let ch = (raw_h * cap).clamp(100.0, max_h);
        (cw, ch)
    }

    pub fn canvas_size(&self) -> (f32, f32) {
        let (cw, ch) = self.card_size();
        (cw + PIN_SHADOW_PAD * 2.0, ch + PIN_SHADOW_PAD * 2.0)
    }

    pub fn docked_placement() -> OverlayPlacement {
        OverlayPlacement::Edge {
            edge: ScreenEdge::Top,
            margin: PIN_NOTCH_MARGIN_TOP,
            align: Align::Center,
            inset: 0.0,
        }
    }

    fn current_origin(&self) -> (f32, f32) {
        if let Some(pos) = self.custom_origin {
            return pos;
        }
        let (canvas_w, _) = self.canvas_size();
        let dw = self
            .handles
            .get()
            .map(|h| h.primary_logical.0)
            .unwrap_or(1440.0);
        (((dw - canvas_w) * 0.5).max(12.0), PIN_NOTCH_MARGIN_TOP)
    }

    fn sync_overlay_geometry(&self) {
        let Some(h) = self.handles.get() else { return };
        let (canvas_w, canvas_h) = self.canvas_size();
        h.pin.resize((canvas_w, canvas_h));
        match self.custom_origin {
            Some((x, y)) => {
                h.pin.set_placement(Some(OverlayPlacement::Rect {
                    x,
                    y,
                    width: canvas_w,
                    height: canvas_h,
                }));
            }
            None => {
                h.pin.set_placement(Some(Self::docked_placement()));
            }
        }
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

    pub fn dock_to_notch(&mut self, tx: &mut Tx) {
        self.zoom = 1.0;
        self.ghost_dim = false;
        self.custom_origin = None;
        self.drag_origin_start = None;
        self.sync_overlay_geometry();
        trigger(tx, TactileCue::Pin);
    }

    pub fn dismiss(&mut self, tx: &mut Tx) {
        self.hovered = false;
        self.copied_flash = false;
        self.custom_origin = None;
        self.drag_origin_start = None;
        trigger(tx, TactileCue::Tick);
        if let Some(h) = self.handles.get() {
            h.pin.release_keys();
            h.pin.fade_out(Duration::from_millis(120));
        }
    }
}

pub fn pin_on_key(s: &mut PinOverlayState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Escape | Key::Command('w') => {
            s.dismiss(tx);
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
            s.dock_to_notch(tx);
            true
        }
        Key::Command('c') => {
            copy_pin_image(s, tx);
            true
        }
        Key::Text(t) if t.eq_ignore_ascii_case("a") => {
            if let Some(id) = s.item_id {
                trigger(tx, TactileCue::Tick);
                open_annotate_for_id(&s.handles, id);
            }
            true
        }
        _ => false,
    }
}

pub fn pin_card_content(s: &PinOverlayState, force_chrome: bool) -> El {
    let p = ThemePreset::Charcoal.palette();
    let ty = TypeScale::for_font(s.font);
    let (cw, ch) = s.card_size();
    let zoom_pct = (s.zoom * 100.0).round() as u32;
    let opacity = if s.ghost_dim { 0.58 } else { 1.0 };
    let show_chrome = force_chrome || s.hovered;

    let mut card = el()
        .key("pin-card")
        .hit()
        .size(cw, ch)
        .radius(R_CARD)
        .continuous_corners()
        .clip_rounded(R_CARD)
        .opacity(opacity)
        .fill(Color::BLACK)
        .border(1.0, Color::WHITE.alpha(if show_chrome { 0.24 } else { 0.14 }))
        .box_shadow(Shadow::core_animation(0.0, 2.0, 5.0, Color::BLACK.alpha(0.34)))
        .box_shadow(Shadow::core_animation(0.0, 10.0, 22.0, Color::BLACK.alpha(0.42)))
        .cursor(Cursor::Grab)
        .on_hover_change(|s: &mut PinOverlayState, hovered: bool, _| {
            s.hovered = hovered;
        })
        .on_drag(|s: &mut PinOverlayState, d, tx| {
            tx.instant();
            match d.phase {
                Phase::Down => {
                    s.drag_origin_start = Some(s.current_origin());
                }
                Phase::Move => {
                    if let Some((ox, oy)) = s.drag_origin_start {
                        let (dw, dh) = s
                            .handles
                            .get()
                            .map(|h| h.primary_logical)
                            .unwrap_or((1440.0, 900.0));
                        let (canvas_w, canvas_h) = s.canvas_size();
                        let nx = (ox + (d.x - d.start_x)).clamp(0.0, (dw - canvas_w).max(0.0));
                        let ny = (oy + (d.y - d.start_y)).clamp(24.0, (dh - canvas_h).max(24.0));
                        s.custom_origin = Some((nx, ny));
                        s.sync_overlay_geometry();
                    }
                }
                Phase::Up => {
                    s.drag_origin_start = None;
                }
            }
        })
        .on_magnify(|s: &mut PinOverlayState, ev: MagnifyEvent, tx: &mut Tx| {
            if ev.delta.abs() > 0.0005 {
                s.set_zoom(s.zoom * (1.0 + ev.delta), tx);
            }
            true
        })
        .on_smart_magnify(|s: &mut PinOverlayState, _, _, tx: &mut Tx| {
            s.dock_to_notch(tx);
            true
        });

    if let Some(px) = &s.pixels {
        card = card.child(
            el().key("pin-image")
                .w_full()
                .h_full()
                .pixels_fit(px, SurfaceFit::Fill),
        );
    } else {
        card = card.center().child(
            text("Pinned Snap").font(ty.label).color(p.text_muted),
        );
    }

    if show_chrome {
        let chrome_swap = Transition::opacity().combined(Transition::offset(0.0, -4.0));
        let top_pill = row()
            .key("pin-chrome-top")
            .hit()
            .pin(Some(8.0), Some(8.0), Some(8.0), None)
            .h(28.0)
            .px(8.0)
            .gap(4.0)
            .center_y()
            .radius(R_CTRL + 1.0)
            .continuous_corners()
            .fill(p.panel_translucent)
            .border(1.0, Color::WHITE.alpha(0.14))
            .box_shadow(Shadow::core_animation(0.0, 4.0, 12.0, Color::BLACK.alpha(0.40)))
            .transition(chrome_swap)
            .child(
                row()
                    .key("pin-dock-badge")
                    .hit()
                    .role("button")
                    .label("Dock to notch and reset size")
                    .h(20.0)
                    .px(6.0)
                    .gap(5.0)
                    .center_y()
                    .radius(4.5)
                    .continuous_corners()
                    .hover(p.surface_hover)
                    .press_scale(0.96)
                    .motion(SPRING_SNAPPY)
                    .on_press(|s: &mut PinOverlayState, tx: &mut Tx| s.dock_to_notch(tx))
                    .child(icon_pin(10.5, p.accent))
                    .child(
                        text(if s.copied_flash {
                            "Copied".to_owned()
                        } else {
                            format!("{zoom_pct}%")
                        })
                        .font(ty.mono)
                        .color(if s.copied_flash { p.accent } else { p.text }),
                    ),
            )
            .child(spacer())
            .child(
                row()
                    .key("pin-zoom-out")
                    .hit()
                    .role("button")
                    .label("Zoom out")
                    .size(20.0, 22.0)
                    .center()
                    .radius(4.5)
                    .hover(p.surface_hover)
                    .press_scale(0.94)
                    .on_press(|s: &mut PinOverlayState, tx: &mut Tx| {
                        s.set_zoom(s.zoom - 0.15, tx);
                        trigger(tx, TactileCue::Tick);
                    })
                    .child(text("−").font(ty.mono).color(p.text_secondary)),
            )
            .child(
                row()
                    .key("pin-zoom-in")
                    .hit()
                    .role("button")
                    .label("Zoom in")
                    .size(20.0, 22.0)
                    .center()
                    .radius(4.5)
                    .hover(p.surface_hover)
                    .press_scale(0.94)
                    .on_press(|s: &mut PinOverlayState, tx: &mut Tx| {
                        s.set_zoom(s.zoom + 0.15, tx);
                        trigger(tx, TactileCue::Tick);
                    })
                    .child(text("+").font(ty.mono).color(p.text_secondary)),
            )
            .child(
                row()
                    .key("pin-opacity-btn")
                    .hit()
                    .role("button")
                    .label("Toggle dim")
                    .size(22.0, 22.0)
                    .center()
                    .radius(4.5)
                    .hover(p.surface_hover)
                    .press_scale(0.94)
                    .on_press(|s: &mut PinOverlayState, tx: &mut Tx| s.toggle_ghost(tx))
                    .child(icon_opacity(
                        12.0,
                        if s.ghost_dim { p.accent } else { p.text_secondary },
                    )),
            )
            .child(
                row()
                    .key("pin-copy-btn")
                    .hit()
                    .role("button")
                    .label("Copy pinned image")
                    .size(22.0, 22.0)
                    .center()
                    .radius(4.5)
                    .hover(p.surface_hover)
                    .press_scale(0.94)
                    .on_press(|s: &mut PinOverlayState, tx: &mut Tx| copy_pin_image(s, tx))
                    .child(icon_copy(
                        11.5,
                        if s.copied_flash { p.accent } else { p.text_secondary },
                    )),
            )
            .children(s.item_id.map(|id| {
                row()
                    .key("pin-edit-btn")
                    .hit()
                    .role("button")
                    .label("Annotate pinned image")
                    .size(22.0, 22.0)
                    .center()
                    .radius(4.5)
                    .hover(p.surface_hover)
                    .press_scale(0.94)
                    .on_press(move |s: &mut PinOverlayState, tx: &mut Tx| {
                        trigger(tx, TactileCue::Tick);
                        open_annotate_for_id(&s.handles, id);
                    })
                    .child(icon_pencil(11.5, p.text_secondary))
            }))
            .child(
                row()
                    .key("pin-close-btn")
                    .hit()
                    .role("button")
                    .label("Unpin capture")
                    .size(22.0, 22.0)
                    .center()
                    .radius(4.5)
                    .hover(p.surface_hover)
                    .press_scale(0.94)
                    .on_press(|s: &mut PinOverlayState, tx: &mut Tx| s.dismiss(tx))
                    .child(icon_close(10.5, p.text_muted)),
            );

        card = card.child(top_pill);
    }

    card
}

pub fn pin_overlay_view(s: &PinOverlayState, _cx: &mut Cx<PinOverlayState>) -> El {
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

    #[test]
    fn initial_card_size_clamps_and_preserves_aspect() {
        let (w, h) = PinOverlayState::initial_card_size((1920, 1080));
        assert!(w <= 380.0 && w >= 180.0);
        assert!(h <= 260.0 && h >= 110.0);
        let ratio = w / h;
        assert!((ratio - 16.0 / 9.0).abs() < 0.05);
    }
}
