//! Zero-latency full-screen GPU screenshot selection overlay.

use std::sync::{Arc, OnceLock};

use rune::{
    Color, Cursor, Cx, El, Key, KeyEvent, Live, Phase, Pixels, Spring, SpringPair, SurfaceFit,
    SystemMaterial, Transition, Tx, col, el, row, text,
};

use crate::model::HudFinish;
use crate::ui::actions::{SharedHandles, finish_region_capture};
use crate::ui::materials::{finish_bottom_rim, material_layer};
use crate::ui::theme::{
    R_CTRL, R_FRAME, SPRING_SNAPPY, ThemePreset, font_label_default, font_mono_default,
};

/// Shared "Drag to capture · Esc to cancel" hint pill used by both the live capture
/// overlay and headless `--scene capture*` previews.
///
/// - `HudFinish::Clean`: classic understated dark machined pill (zero live shaders).
/// - `HudFinish::TitaniumAfterburner` / `HudFinish::MetallicCaustic`: brushed dark metal
///   capsule powered by a prewarmed GPU WGSL shader tracking live cursor X (`Live<[f32; 2]>`).
pub fn capture_hint_pill(
    finish: HudFinish,
    pointer: &Live<[f32; 2]>,
    display_size: (f32, f32),
    dragging: bool,
) -> El {
    let p = ThemePreset::Charcoal.palette();
    if finish == HudFinish::Clean {
        return row()
            .key("capture-hint")
            .h(30.0)
            .px(12.0)
            .center_y()
            .radius(R_FRAME)
            .continuous_corners()
            .fill(p.panel_translucent)
            .border(1.0, p.border_strong)
            .motion(SPRING_SNAPPY)
            .child(
                text("Drag to capture  ·  Esc to cancel")
                    .font(font_label_default())
                    .color(p.text_secondary),
            );
    }

    let intensity = if dragging { 0.52 } else { 1.0 };
    let mat_bg = material_layer(
        "capture-hint-material",
        finish,
        Some(pointer),
        None,
        display_size.0,
        intensity,
        true,
        [17.0; 4],
    );

    let content = row()
        .key("capture-hint-content")
        .h(34.0)
        .px(15.0)
        .gap(7.0)
        .center_y()
        .child(
            text("Drag to capture")
                .font(font_label_default())
                .color(Color::WHITE.alpha(0.94))
                .text_shadow(0.0, 1.0, 2.5, Color::BLACK.alpha(0.65)),
        )
        .child(
            text("·")
                .font(font_label_default())
                .color(Color::WHITE.alpha(0.36)),
        )
        .child(
            text("Esc to cancel")
                .font(font_label_default())
                .color(Color::WHITE.alpha(0.64))
                .text_shadow(0.0, 1.0, 2.5, Color::BLACK.alpha(0.55)),
        );

    let mut pill = el()
        .key("capture-hint")
        .h(34.0)
        .radius(17.0)
        .continuous_corners()
        .clip_rounded(17.0)
        .system_material(SystemMaterial::Glass)
        .border_gradient(1.0, Color::WHITE.alpha(0.22), finish_bottom_rim(finish))
        .shadow(10.0, 24.0, Color::BLACK.alpha(0.52))
        .shadow(2.0, 6.0, Color::BLACK.alpha(0.36))
        .opacity(if dragging { 0.82 } else { 1.0 })
        .motion(SPRING_SNAPPY);
    if let Some(bg) = mat_bg {
        pill = pill.child(bg);
    }
    pill.child(content)
}

pub struct CaptureOverlayState {
    /// True while the capture reticle is actively shown; false while hidden/prewarmed so
    /// Rune's `OverlaySpec::animate_reveal()` plays the full spring+blur entrance on every hotkey press.
    pub active: bool,
    /// Optional synthetic backdrop used only in headless `--scene capture` previews.
    pub preview_pixels: Option<Pixels>,
    pub finish: HudFinish,
    pub display_origin: (f32, f32),
    pub display_logical_size: (f32, f32),
    pub display_scale: f32,
    pub source_app: Option<String>,
    pub pointer: Live<[f32; 2]>,
    pub selection: Option<[f32; 4]>,
    pub handles: Arc<OnceLock<SharedHandles>>,
}

impl CaptureOverlayState {
    pub fn new(
        finish: HudFinish,
        display_origin: (f32, f32),
        display_logical_size: (f32, f32),
        display_scale: f32,
        handles: Arc<OnceLock<SharedHandles>>,
    ) -> Self {
        Self {
            active: false,
            preview_pixels: None,
            finish,
            display_origin,
            display_logical_size,
            display_scale,
            source_app: None,
            pointer: Live::new([display_logical_size.0 * 0.5, display_logical_size.1 * 0.5]),
            selection: None,
            handles,
        }
    }

    pub fn reset_for_live_capture(&mut self) {
        self.active = true;
        self.preview_pixels = None;
        self.selection = None;
        self.source_app = None;
        if let Some(h) = self.handles.get() {
            h.capture.set_follow_pointer(true);
        }
    }
}

pub fn capture_on_key(s: &mut CaptureOverlayState, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    if ev.key == Key::Escape {
        s.active = false;
        s.selection = None;
        if let Some(h) = s.handles.get() {
            h.capture.set_follow_pointer(true);
            h.capture.release_keys();
            h.capture.hide();
        }
        return true;
    }
    false
}

pub fn capture_overlay_view(s: &CaptureOverlayState, cx: &mut Cx<CaptureOverlayState>) -> El {
    let p = ThemePreset::Charcoal.palette();
    let scrim = Color::BLACK.alpha(0.32);
    let live_scale = cx.env().scale.max(1.0);

    if !s.active && s.preview_pixels.is_none() {
        return el().key("capture-root").w_full().h_full();
    }

    let mut root = el()
        .key("capture-root")
        .w_full()
        .h_full()
        .hit()
        .cursor(Cursor::Crosshair)
        .on_screen_layout(|s: &mut CaptureOverlayState, rect: [f32; 4]| {
            if rect[2] > 1.0 && rect[3] > 1.0 {
                s.display_origin = (rect[0], rect[1]);
                s.display_logical_size = (rect[2], rect[3]);
            }
        })
        .on_pointer_move_local(|s: &mut CaptureOverlayState, pt, tx| {
            let cur = s.pointer.get();
            s.pointer.set([
                cur[0] + (pt.window_x - cur[0]) * 0.14,
                cur[1] + (pt.window_y - cur[1]) * 0.14,
            ]);
            tx.live_only();
        })
        .on_drag(|s: &mut CaptureOverlayState, drag, tx| {
            tx.instant();
            if drag.cancelled() {
                s.selection = None;
                if let Some(h) = s.handles.get() {
                    h.capture.set_follow_pointer(true);
                }
                return;
            }
            if drag.phase == Phase::Down {
                if let Some(h) = s.handles.get() {
                    h.capture.set_follow_pointer(false);
                }
            }
            let scale = tx.scale().max(1.0);
            s.display_scale = scale;
            if drag.w > 1.0 && drag.h > 1.0 {
                s.display_logical_size = (drag.w, drag.h);
            }
            if let Some((sx_px, sy_px)) = drag.screen_point() {
                s.display_origin = (
                    (sx_px as f32 / scale) - drag.x,
                    (sy_px as f32 / scale) - drag.y,
                );
            }
            let x0 = drag.start_x.min(drag.x).max(0.0);
            let y0 = drag.start_y.min(drag.y).max(0.0);
            let w = (drag.x - drag.start_x).abs();
            let h = (drag.y - drag.start_y).abs();
            s.selection = Some([x0, y0, w, h]);
            if drag.phase == Phase::Up {
                if let Some(h_ref) = s.handles.get() {
                    h_ref.capture.set_follow_pointer(true);
                }
                if w >= 8.0 && h >= 8.0 {
                    finish_region_capture(s, [x0, y0, w, h]);
                } else {
                    s.selection = None;
                }
            }
        });

    if let Some(px) = &s.preview_pixels {
        root = root.child(
            el().key("capture-backdrop")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .pixels_fit(px, SurfaceFit::Fill),
        );
    }

    if let Some([sx, sy, sw, sh]) = s.selection {
        let top_h = sy.max(0.0);
        let left_w = sx.max(0.0);
        let right_x = sx + sw;
        let bottom_y = sy + sh;

        root = root
            .child(
                el().key("scrim-top")
                    .pin(Some(0.0), Some(0.0), Some(0.0), None)
                    .h(top_h)
                    .fill(scrim),
            )
            .child(
                el().key("scrim-bottom")
                    .pin(Some(0.0), Some(bottom_y), Some(0.0), Some(0.0))
                    .fill(scrim),
            )
            .child(
                el().key("scrim-left")
                    .absolute(0.0, top_h)
                    .size(left_w, sh)
                    .fill(scrim),
            )
            .child(
                el().key("scrim-right")
                    .pin(Some(right_x), Some(top_h), Some(0.0), None)
                    .h(sh)
                    .fill(scrim),
            );

        root = root.child(
            el().key("selection-frame")
                .absolute(sx, sy)
                .size(sw, sh)
                .border(1.5, Color::WHITE.alpha(0.90)),
        );

        let badge_y = if sy > 34.0 { sy - 28.0 } else { sy + sh + 8.0 };
        let px_w = (sw * live_scale).round() as u32;
        let px_h = (sh * live_scale).round() as u32;

        root = root.child(
            row()
                .key("selection-dims")
                .absolute(sx.max(12.0), badge_y)
                .h(22.0)
                .px(8.0)
                .center_y()
                .radius(R_CTRL)
                .fill(p.panel_translucent)
                .border(1.0, p.border_strong)
                .child(text(format!("{px_w} × {px_h}")).font(font_mono_default()).color(p.text)),
        );
    } else {
        root = root.child(
            el().key("scrim-full")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(Color::BLACK.alpha(0.14))
                .transition(
                    Transition::opacity()
                        .springs(SpringPair::new(Spring::new(0.24, 0.0), Spring::new(0.16, 0.0))),
                ),
        );
    }

    let pill_reveal = Transition::opacity()
        .combined(Transition::scale(0.76))
        .combined(Transition::offset(0.0, 34.0))
        .combined(Transition::blur(6.0))
        .springs(SpringPair::new(Spring::new(0.36, 0.20), Spring::new(0.18, 0.0)));

    let hint = col()
        .key("capture-hint-wrap")
        .pin(Some(0.0), None, Some(0.0), Some(28.0))
        .items_center()
        .child(
            capture_hint_pill(
                s.finish,
                &s.pointer,
                s.display_logical_size,
                s.selection.is_some(),
            )
            .transition(pill_reveal),
        );

    root.child(hint)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn capture_hint_pill_animates_on_reveal() {
        let state = CaptureOverlayState::new(
            HudFinish::TitaniumAfterburner,
            (0.0, 0.0),
            (720.0, 500.0),
            2.0,
            Arc::new(OnceLock::new()),
        );
        let mut rt = Runtime::new(state, capture_overlay_view, (720.0, 500.0), Env::new(true, 2.0));
        rt.frame(0.0);
        assert!(
            rt.presented("capture-hint").is_none(),
            "hint pill should stay unmounted while capture overlay is hidden"
        );

        rt.update(|s, _| s.reset_for_live_capture());
        rt.frame(0.016);
        let (rect_start, _) = rt
            .presented("capture-hint")
            .expect("capture-hint should mount on activation");
        assert!(rt.animating, "capture-hint reveal should actively animate");

        for step in 2..=25 {
            rt.frame(step as f64 * 0.016);
        }
        let (rect_later, _) = rt
            .presented("capture-hint")
            .expect("capture-hint should remain mounted");
        assert!(
            rect_start[1] > rect_later[1] + 5.0,
            "capture-hint should glide upward on reveal: start_y={} later_y={}",
            rect_start[1],
            rect_later[1]
        );
    }
}
