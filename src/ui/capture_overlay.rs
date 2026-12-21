//! Zero-latency full-screen GPU screenshot selection overlay.
//!
//! Appears instantaneously (<10ms) over the live desktop with zero pre-capture lag:
//! - While dragging, 4 outer dim scrim panels surround a 100% transparent live cutout
//!   framed in Signal Vermilion with square corner brackets and live dimensions.
//! - On pointer release, only the selected rectangle is captured directly via macOS
//!   `screencapture -x -R...` off-thread, immediately copied to clipboard, and shown
//!   in the bottom-center (or notch) HUD.

use std::sync::{Arc, OnceLock};

use rune::{
    Color, Cursor, Cx, El, Key, KeyEvent, Live, Phase, Pixels, SurfaceFit, Tx, col, el, row, text,
};

use crate::ui::SharedHandles;
use crate::ui::theme::{
    R_CTRL, R_FRAME, SPRING_SNAPPY, ThemePreset, font_mono_label, font_mono_micro, keycap,
    status_led, v_seam,
};

pub struct CaptureOverlayState {
    /// Optional synthetic backdrop used ONLY in headless `--scene capture` previews.
    pub preview_pixels: Option<Pixels>,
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
        display_origin: (f32, f32),
        display_logical_size: (f32, f32),
        display_scale: f32,
        handles: Arc<OnceLock<SharedHandles>>,
    ) -> Self {
        Self {
            preview_pixels: None,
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
        self.preview_pixels = None;
        self.selection = None;
        self.source_app = None;
    }
}

pub fn capture_on_key(s: &mut CaptureOverlayState, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    if ev.key == Key::Escape {
        s.selection = None;
        if let Some(h) = s.handles.get() {
            h.capture.hide();
        }
        return true;
    }
    false
}

pub fn capture_overlay_view(s: &CaptureOverlayState, _cx: &mut Cx<CaptureOverlayState>) -> El {
    let p = ThemePreset::Raptor.palette();
    let (dw, dh) = s.display_logical_size;
    let scrim = Color::BLACK.alpha(0.36);

    let mut root = el()
        .key("capture-root")
        .w_full()
        .h_full()
        .hit()
        .cursor(Cursor::Crosshair)
        .on_pointer_move_local(|s: &mut CaptureOverlayState, pt, tx| {
            s.pointer.set([pt.window_x, pt.window_y]);
            tx.live_only();
        })
        .on_drag(|s: &mut CaptureOverlayState, drag, tx| {
            tx.instant();
            if drag.cancelled() {
                s.selection = None;
                return;
            }
            let x0 = drag.start_x.min(drag.x).max(0.0);
            let y0 = drag.start_y.min(drag.y).max(0.0);
            let w = (drag.x - drag.start_x).abs();
            let h = (drag.y - drag.start_y).abs();
            s.selection = Some([x0, y0, w, h]);
            if drag.phase == Phase::Up {
                if w >= 8.0 && h >= 8.0 {
                    crate::ui::finish_region_capture(s, [x0, y0, w, h]);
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
        let right_x = (sx + sw).min(dw);
        let bottom_y = (sy + sh).min(dh);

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

        let corner = |key: &'static str, cx: f32, cy: f32| {
            el().key(key)
                .size(7.0, 7.0)
                .radius(1.0)
                .fill(Color::WHITE)
                .border(1.5, p.signal)
                .absolute(cx - 3.5, cy - 3.5)
        };

        root = root.child(
            el().key("selection-frame")
                .absolute(sx, sy)
                .size(sw, sh)
                .border(1.5, p.signal)
                .child(corner("c-nw", 0.0, 0.0))
                .child(corner("c-ne", sw, 0.0))
                .child(corner("c-sw", 0.0, sh))
                .child(corner("c-se", sw, sh)),
        );

        let badge_y = if sy > 36.0 { sy - 30.0 } else { sy + sh + 8.0 };
        let px_w = (sw * s.display_scale).round() as u32;
        let px_h = (sh * s.display_scale).round() as u32;

        root = root.child(
            row()
                .key("selection-dims")
                .absolute(sx.max(12.0), badge_y)
                .h(22.0)
                .px(8.0)
                .gap(6.0)
                .center_y()
                .radius(R_CTRL)
                .fill(p.panel_translucent)
                .border(1.0, p.border_strong)
                .child(status_led(p.signal, 5.0))
                .child(
                    text(format!("{px_w} × {px_h} PX"))
                        .font(font_mono_micro())
                        .color(p.text),
                ),
        );
    } else {
        root = root
            .child(
                el().key("scrim-full")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .fill(Color::BLACK.alpha(0.18)),
            )
            .child(
                el().key("live-reticle")
                    .size(16.0, 16.0)
                    .radius(2.0)
                    .border(1.5, p.signal)
                    .fill(p.signal.alpha(0.14))
                    .pin(Some(-8.0), Some(-8.0), None, None)
                    .live_offset(&s.pointer),
            );
    }

    let hint = col()
        .key("capture-hint-wrap")
        .pin(Some(0.0), None, Some(0.0), Some(32.0))
        .items_center()
        .child(
            row()
                .key("capture-hint")
                .h(32.0)
                .px(12.0)
                .gap(9.0)
                .center_y()
                .radius(R_FRAME)
                .fill(p.panel_translucent)
                .border(1.0, p.border_strong)
                .motion(SPRING_SNAPPY)
                .child(status_led(p.signal, 6.0))
                .child(
                    text("DRAG REGION · COPIES TO CLIPBOARD")
                        .font(font_mono_label())
                        .color(p.text),
                )
                .child(v_seam(p, 14.0))
                .child(keycap("ESC", p))
                .child(text("CANCEL").font(font_mono_micro()).color(p.text_muted)),
        );

    root.child(hint)
}
