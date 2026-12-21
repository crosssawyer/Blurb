//! Centered, tactile floating HUD for Blurb:
//! - `HudPosition::Bottom` — floating matte hardware pill anchored at bottom-center.
//! - `HudPosition::Top`    — floating matte hardware pill anchored cleanly below the menu bar.
//! - `HudPosition::Notch`  — authentic MacBook Notch pop-out flush at `y = 0` with
//!   concave bezel ears, hardware-black `#000000` housing, and webcam-safe top clearance
//!   (inspired by Hex, boring.notch, and DynamicNotchKit).
//!
//! Uses a single reusable `Condvar` deadline thread for auto-hide timers:
//! zero idle CPU, zero thread-spawn churn on hover/toast events.

use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use rune::{
    Color, Cursor, Cx, DragItem, DragOutcome, El, Key, KeyEvent, Pixels, Shadow, SurfaceFit,
    SystemMaterial, TextEdit, Transition, Tx, col, el, row, spacer, text, text_input,
};

use crate::model::{BindSlot, FontPreset, HudDensity, HudPosition, Keybinds, NotchGeometry};
use crate::ui::actions::{
    SharedHandles, open_annotate_for_id, open_inbox, promote_capture_to_todo,
    save_note_from_notch, trigger_screen_capture,
};
use crate::ui::icons::icon_close;
use crate::ui::theme::{
    Palette, R_CARD, R_CTRL, R_FRAME, SPRING_NOTCH, SPRING_SNAPPY, ThemePreset, TypeScale,
    chassis_shadow_ambient, chassis_shadow_contact, grain_overlay, h_seam, inset_recess,
    inset_top_light, keycap, style_primary_btn, style_tactile_btn, v_seam,
};

pub const NOTCH_CANVAS: (f32, f32) = (600.0, 220.0);
pub const NOTCH_EAR: f32 = 14.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotchMode {
    Idle,
    Hover,
    Captured,
    NoteComposer,
    Toast {
        message: String,
        is_agent: bool,
    },
}

/// Reusable single-thread deadline timer (0% idle CPU, instant cancel/reschedule).
struct AutoHideTimer {
    slot: Arc<(Mutex<Option<(Instant, u64)>>, Condvar)>,
}

impl AutoHideTimer {
    fn new(handles: Arc<OnceLock<SharedHandles>>) -> Self {
        let slot = Arc::new((Mutex::new(None::<(Instant, u64)>), Condvar::new()));
        let bg = slot.clone();
        std::thread::spawn(move || {
            let (lock, cvar) = &*bg;
            let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                match *guard {
                    None => {
                        guard = cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
                    }
                    Some((deadline, token)) => {
                        let now = Instant::now();
                        if now >= deadline {
                            *guard = None;
                            drop(guard);
                            if let Some(h) = handles.get() {
                                h.notch.update(move |n, _| {
                                    if n.hide_gen == token
                                        && !n.dragging_thumb
                                        && !(n.hovered && matches!(n.mode, NotchMode::Captured))
                                    {
                                        n.collapse_to_idle();
                                    }
                                });
                            }
                            guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                        } else {
                            let (g, _) = cvar
                                .wait_timeout(guard, deadline - now)
                                .unwrap_or_else(|e| e.into_inner());
                            guard = g;
                        }
                    }
                }
            }
        });
        Self { slot }
    }

    fn arm(&self, secs: f64, token: u64) {
        let (lock, cvar) = &*self.slot;
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        *guard = if secs > 0.0 {
            Some((Instant::now() + Duration::from_secs_f64(secs), token))
        } else {
            None
        };
        cvar.notify_one();
    }

    fn cancel(&self) {
        let (lock, cvar) = &*self.slot;
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;
        cvar.notify_one();
    }
}

pub struct NotchState {
    pub theme: ThemePreset,
    pub font: FontPreset,
    pub position: HudPosition,
    pub density: HudDensity,
    pub geom: NotchGeometry,
    pub keybinds: Keybinds,
    pub mode: NotchMode,
    pub hovered: bool,
    pub open_todos: usize,
    pub last_capture_id: Option<u64>,
    pub last_capture_path: Option<String>,
    pub last_capture_dims: (u32, u32),
    pub last_capture_app: Option<String>,
    pub last_thumb: Option<Pixels>,
    pub dragging_thumb: bool,
    /// `Some(0.0..=1.0)` while the GPU liquid bubble-pop burst is playing on drag-out.
    pub pop_progress: Option<f32>,
    pop_gen: u64,
    pub note_input: TextEdit,
    pub auto_hide_secs: u64,
    pub hide_gen: u64,
    pub handles: Arc<OnceLock<SharedHandles>>,
    timer: Option<AutoHideTimer>,
}

impl NotchState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        open_todos: usize,
        theme: ThemePreset,
        font: FontPreset,
        position: HudPosition,
        density: HudDensity,
        auto_hide_secs: u64,
        geom: NotchGeometry,
        keybinds: Keybinds,
        handles: Arc<OnceLock<SharedHandles>>,
    ) -> Self {
        let timer = Some(AutoHideTimer::new(handles.clone()));
        Self {
            theme,
            font,
            position,
            density,
            geom,
            keybinds,
            mode: NotchMode::Idle,
            hovered: false,
            open_todos,
            last_capture_id: None,
            last_capture_path: None,
            last_capture_dims: (0, 0),
            last_capture_app: None,
            last_thumb: None,
            dragging_thumb: false,
            pop_progress: None,
            pop_gen: 0,
            note_input: TextEdit::new(""),
            auto_hide_secs,
            hide_gen: 0,
            handles,
            timer,
        }
    }

    /// Lightweight constructor for headless `--snap` previews (spawns no background timer thread).
    #[allow(clippy::too_many_arguments)]
    pub fn new_preview(
        open_todos: usize,
        theme: ThemePreset,
        font: FontPreset,
        position: HudPosition,
        density: HudDensity,
        auto_hide_secs: u64,
        geom: NotchGeometry,
        keybinds: Keybinds,
        handles: Arc<OnceLock<SharedHandles>>,
    ) -> Self {
        Self {
            theme,
            font,
            position,
            density,
            geom,
            keybinds,
            mode: NotchMode::Idle,
            hovered: false,
            open_todos,
            last_capture_id: None,
            last_capture_path: None,
            last_capture_dims: (0, 0),
            last_capture_app: None,
            last_thumb: None,
            dragging_thumb: false,
            pop_progress: None,
            pop_gen: 0,
            note_input: TextEdit::new(""),
            auto_hide_secs,
            hide_gen: 0,
            handles,
            timer: None,
        }
    }

    pub fn schedule_auto_hide(&mut self, secs: f64) {
        self.hide_gen = self.hide_gen.wrapping_add(1);
        if let Some(timer) = &self.timer {
            timer.arm(secs, self.hide_gen);
        }
    }

    pub fn cancel_auto_hide(&mut self) {
        self.hide_gen = self.hide_gen.wrapping_add(1);
        if let Some(timer) = &self.timer {
            timer.cancel();
        }
    }

    pub fn enter_note_composer(&mut self, attach_last_capture: bool) {
        if !attach_last_capture {
            self.last_capture_id = None;
            self.last_capture_path = None;
            self.last_thumb = None;
            self.last_capture_dims = (0, 0);
        }
        self.dragging_thumb = false;
        self.note_input = TextEdit::new("");
        self.note_input.focused = true;
        self.mode = NotchMode::NoteComposer;
        self.cancel_auto_hide();
        if let Some(h) = self.handles.get() {
            h.notch.request_keys();
        }
    }

    pub fn collapse_to_idle(&mut self) {
        self.note_input.focused = false;
        self.dragging_thumb = false;
        self.pop_progress = None;
        self.mode = NotchMode::Idle;
        self.cancel_auto_hide();
        if let Some(h) = self.handles.get() {
            h.notch.release_keys();
            h.notch.fade_out(Duration::from_millis(160));
        }
    }

    /// Launches a crisp 440ms 60fps GPU liquid bubble-pop burst (zero idle CPU after completion).
    pub fn trigger_bubble_pop(&mut self) {
        self.pop_gen = self.pop_gen.wrapping_add(1);
        let burst_gen = self.pop_gen;
        self.pop_progress = Some(0.0);
        let handles = self.handles.clone();
        std::thread::spawn(move || {
            const DURATION_SECS: f32 = 0.44;
            let start = Instant::now();
            loop {
                std::thread::sleep(Duration::from_millis(16));
                let t = (start.elapsed().as_secs_f32() / DURATION_SECS).min(1.0);
                let Some(h) = handles.get() else { break };
                let done = t >= 1.0;
                h.notch.update(move |n, _| {
                    if n.pop_gen == burst_gen {
                        n.pop_progress = if done { None } else { Some(t) };
                    }
                });
                if done {
                    break;
                }
            }
        });
    }

    pub fn on_thumb_drag_start(&mut self) {
        self.dragging_thumb = true;
        self.cancel_auto_hide();
        self.trigger_bubble_pop();
    }

    pub fn on_thumb_drag_end(&mut self, outcome: DragOutcome) {
        self.dragging_thumb = false;
        match outcome {
            DragOutcome::Copied | DragOutcome::Moved | DragOutcome::Linked => {
                self.trigger_bubble_pop();
                self.show_toast("Dropped capture", false, 1.6);
            }
            _ => {
                if matches!(self.mode, NotchMode::Captured)
                    && !self.hovered
                    && self.auto_hide_secs > 0
                {
                    self.schedule_auto_hide(self.auto_hide_secs as f64);
                }
            }
        }
    }

    pub fn show_toast(&mut self, message: impl Into<String>, is_agent: bool, duration_secs: f64) {
        self.note_input.focused = false;
        self.mode = NotchMode::Toast {
            message: message.into(),
            is_agent,
        };
        if let Some(h) = self.handles.get() {
            h.notch.release_keys();
        }
        self.schedule_auto_hide(duration_secs);
    }
}

pub fn notch_on_key(s: &mut NotchState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match s.mode {
        NotchMode::Captured => match &ev.key {
            Key::Text(t) if t.eq_ignore_ascii_case(&s.keybinds.hud_note) => {
                s.enter_note_composer(true);
                true
            }
            Key::Text(t) if t.eq_ignore_ascii_case(&s.keybinds.hud_todo) => {
                if let Some(id) = s.last_capture_id {
                    s.open_todos = promote_capture_to_todo(&s.handles, id);
                    s.show_toast("Added to To-Dos", false, 1.8);
                }
                true
            }
            Key::Text(t) if t.eq_ignore_ascii_case(&s.keybinds.hud_annotate) => {
                if let Some(id) = s.last_capture_id {
                    open_annotate_for_id(&s.handles, id);
                    s.collapse_to_idle();
                }
                true
            }
            Key::Escape => {
                s.collapse_to_idle();
                true
            }
            _ => false,
        },
        NotchMode::NoteComposer => match &ev.key {
            Key::Escape => {
                s.collapse_to_idle();
                true
            }
            Key::Enter => {
                submit_notch_note(s, tx);
                true
            }
            _ => false,
        },
        NotchMode::Hover | NotchMode::Idle | NotchMode::Toast { .. } => {
            if ev.key == Key::Escape {
                s.collapse_to_idle();
                return true;
            }
            false
        }
    }
}

pub fn submit_notch_note(s: &mut NotchState, _tx: &mut Tx) {
    let blurb = s.note_input.text.trim().to_owned();
    if blurb.is_empty() {
        s.collapse_to_idle();
        return;
    }
    let attach_id = s.last_capture_id;
    let open_count = save_note_from_notch(&s.handles, attach_id, blurb);
    s.open_todos = open_count;
    s.note_input.clear();
    let msg = if attach_id.is_some() {
        "Saved note to To-Dos"
    } else {
        "Added to To-Dos"
    };
    s.show_toast(msg, false, 1.8);
}

fn even(v: f32) -> f32 {
    (v / 2.0).round() * 2.0
}

fn hover_segment(
    key: &'static str,
    label: &'static str,
    p: Palette,
    ty: TypeScale,
    on_click: impl Fn(&mut NotchState, &mut Tx) + 'static,
) -> El {
    row()
        .key(key)
        .hit()
        .role("button")
        .label(label)
        .grow(1.0)
        .h_full()
        .px(12.0)
        .center()
        .radius(R_CTRL)
        .continuous_corners()
        .hover(p.surface_hover)
        .press_scale(0.97)
        .motion(SPRING_SNAPPY)
        .on_press(on_click)
        .child(text(label).font(ty.label).color(p.text))
}

fn thumb_frame(
    thumb: Option<&Pixels>,
    can_drag: bool,
    dragging: bool,
    w: f32,
    h: f32,
    p: Palette,
    ty: TypeScale,
) -> El {
    let mut box_el = el()
        .key("notch-thumb")
        .size(w, h)
        .radius(5.0)
        .continuous_corners()
        .clip_rounded(5.0)
        .fill(p.well)
        .border(1.0, if dragging { p.primary_top } else { p.border });

    if can_drag {
        box_el = box_el
            .hit()
            .cursor(if dragging {
                Cursor::Grabbing
            } else {
                Cursor::Grab
            })
            .hover_scale(1.06)
            .scale(if dragging { 0.84 } else { 1.0 })
            .opacity(if dragging { 0.34 } else { 1.0 })
            .motion(SPRING_SNAPPY)
            .drag_out(|s: &NotchState| {
                s.last_capture_path
                    .as_deref()
                    .filter(|p| !p.is_empty())
                    .map(|p| DragItem::new().file(p))
            })
            .on_drag_start(|s: &mut NotchState, _| s.on_thumb_drag_start())
            .on_drag_end(|s: &mut NotchState, outcome, _| s.on_thumb_drag_end(outcome));
    }

    if let Some(px) = thumb {
        box_el.child(el().w_full().h_full().pixels_fit(px, SurfaceFit::Fill))
    } else {
        box_el
            .center()
            .child(text("PNG").font(ty.small).color(p.text_muted))
    }
}

/// Exact thumbnail center `(cx, cy)` in `NOTCH_CANVAS` coordinates so the liquid
/// bubble-pop burst erupts directly from the dragged screenshot slot and spills freely
/// past the notch bezel into open screen space.
fn thumb_pop_origin(s: &NotchState) -> (f32, f32) {
    let (cw, ch) = NOTCH_CANVAS;
    match s.position {
        HudPosition::Notch => {
            let nh = even(s.geom.height.clamp(28.0, 44.0));
            let (w, h, _) = notch_popout_dimensions(&s.mode, s.density, s.geom);
            let left = (cw - w) * 0.5;
            match s.density {
                HudDensity::Compact => (left + 25.0, h * 0.5),
                HudDensity::Standard => (left + 52.0, nh + 4.0 + (h - nh - 18.0) * 0.5),
            }
        }
        HudPosition::Top => {
            let (w, h) = notch_dimensions(&s.mode, s.density);
            let left = (cw - w) * 0.5;
            let cx = left + if s.density == HudDensity::Compact { 26.0 } else { 45.0 };
            (cx, 8.0 + h * 0.5)
        }
        HudPosition::Bottom => {
            let (w, h) = notch_dimensions(&s.mode, s.density);
            let left = (cw - w) * 0.5;
            let top = ch - 16.0 - h;
            let cx = left + if s.density == HudDensity::Compact { 26.0 } else { 45.0 };
            (cx, top + h * 0.5)
        }
    }
}

/// Non-hitting GPU liquid bubble-pop burst overlay: double expanding shockwave rings,
/// brief warm core flash, and 10 radial matte-terracotta & pearl micro-droplets arcing
/// outward with subtle gravity as the screenshot detaches from the notch.
pub(crate) fn bubble_pop_layer(s: &NotchState, p: Palette) -> Option<El> {
    let t = s.pop_progress?.clamp(0.0, 1.0);
    let (cx, cy) = thumb_pop_origin(s);
    let ease = 1.0 - (1.0 - t).powi(3);
    let fade = (1.0 - t).powf(1.25);

    let mut layer = el()
        .key("bubble-pop-layer")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));

    // 1. Brief warm center pop flash (t < 0.34)
    if t < 0.34 {
        let ft = t / 0.34;
        let flash_r = 12.0 + 24.0 * (1.0 - (1.0 - ft).powi(2));
        let flash_alpha = (1.0 - ft).powi(2) * 0.38;
        layer = layer.child(
            el().key("pop-flash")
                .absolute(cx - flash_r, cy - flash_r)
                .size(flash_r * 2.0, flash_r * 2.0)
                .radius(flash_r)
                .fill(p.primary_top.alpha(flash_alpha)),
        );
    }

    // 2. Primary expanding glossy bubble shockwave ring
    let r1 = 16.0 + 56.0 * ease;
    let stroke1 = (3.4 * (1.0 - t * 0.78)).max(0.75);
    layer = layer.child(
        el().key("pop-ring-outer")
            .absolute(cx - r1, cy - r1)
            .size(r1 * 2.0, r1 * 2.0)
            .radius(r1)
            .border(stroke1, p.primary_top.alpha(0.92 * fade))
            .box_shadow(Shadow::core_animation(
                0.0,
                0.0,
                14.0 * (1.0 - t * 0.5),
                p.primary_top.alpha(0.35 * fade),
            )),
    );

    // 3. Secondary delayed warm-pearl inner ripple ring
    if t > 0.06 {
        let t2 = ((t - 0.06) / 0.94).clamp(0.0, 1.0);
        let ease2 = 1.0 - (1.0 - t2).powi(3);
        let fade2 = (1.0 - t2).powf(1.35);
        let r2 = 10.0 + 40.0 * ease2;
        let stroke2 = (2.2 * (1.0 - t2 * 0.75)).max(0.6);
        layer = layer.child(
            el().key("pop-ring-inner")
                .absolute(cx - r2, cy - r2)
                .size(r2 * 2.0, r2 * 2.0)
                .radius(r2)
                .border(stroke2, Color::srgb(0xF6F0E8).alpha(0.76 * fade2)),
        );
    }

    // 4. 10 radial liquid droplets (terracotta, warm apricot & pearl) with subtle gravity arc
    const DROPLETS: [(f32, f32, f32, u8); 10] = [
        // (angle_deg, distance_px, base_diameter_px, color_kind: 0=terracotta, 1=pearl, 2=apricot)
        (22.0, 62.0, 7.5, 0),
        (56.0, 76.0, 8.5, 1),
        (92.0, 68.0, 6.5, 0),
        (124.0, 78.0, 8.0, 2),
        (158.0, 58.0, 6.0, 1),
        (198.0, 52.0, 5.5, 0),
        (238.0, 46.0, 5.0, 1),
        (282.0, 44.0, 4.8, 2),
        (324.0, 56.0, 6.2, 0),
        (74.0, 46.0, 4.4, 1),
    ];

    for (idx, &(deg, dist, base_d, kind)) in DROPLETS.iter().enumerate() {
        let rad = deg.to_radians();
        let travel = dist * ease;
        let gravity = 16.0 * t * t;
        let dx = rad.cos() * travel;
        let dy = rad.sin() * travel + gravity;
        // Brief initial swell then taper cleanly to zero
        let size_scale = if t < 0.16 {
            0.75 + (t / 0.16) * 0.40
        } else {
            (1.15 * (1.0 - (t - 0.16) / 0.84)).max(0.0)
        };
        let d = (base_d * size_scale).max(0.0);
        if d < 0.6 {
            continue;
        }
        let col = match kind {
            0 => p.primary_top,
            1 => Color::srgb(0xF6F0E8),
            _ => Color::srgb(0xE89468),
        };
        let alpha = (0.95 * (1.0 - t).powf(0.9)).clamp(0.0, 1.0);
        layer = layer.child(
            el().key(format!("pop-drop-{idx}"))
                .absolute(cx + dx - d * 0.5, cy + dy - d * 0.5)
                .size(d, d)
                .radius(d * 0.5)
                .fill(col.alpha(alpha)),
        );
    }

    Some(layer)
}

/// Snappy liquid recoil impulse on the notch housing when a thumbnail pops free.
fn pop_recoil_scale(pop_progress: Option<f32>) -> f32 {
    match pop_progress {
        Some(t) => {
            let t = t.clamp(0.0, 1.0);
            1.0 + 0.024 * (t * std::f32::consts::PI).sin() * (1.0 - t)
        }
        None => 1.0,
    }
}

/// GPU-antialiased concave MacBook bezel "ear" (inverted quarter-circle fillet).
pub fn notch_ear(left: bool) -> El {
    let center = if left {
        [0.0, NOTCH_EAR]
    } else {
        [NOTCH_EAR, NOTCH_EAR]
    };
    el().size(NOTCH_EAR, NOTCH_EAR)
        .fill(Color::BLACK)
        .cutout_circle(center, NOTCH_EAR - 0.5, NOTCH_EAR + 0.35)
}

/// Dimensions of the floating Bottom-Center pill.
pub fn notch_dimensions(mode: &NotchMode, density: HudDensity) -> (f32, f32) {
    match mode {
        NotchMode::Idle => (156.0, 34.0),
        NotchMode::Hover => (268.0, 38.0),
        NotchMode::Captured => match density {
            HudDensity::Standard => (462.0, 78.0),
            HudDensity::Compact => (248.0, 40.0),
        },
        NotchMode::NoteComposer => (468.0, 128.0),
        NotchMode::Toast { .. } => (268.0, 38.0),
    }
}

/// Dimensions `(body_w, body_h, bottom_radius)` for the authentic MacBook Notch pop-out.
pub fn notch_popout_dimensions(
    mode: &NotchMode,
    density: HudDensity,
    geom: NotchGeometry,
) -> (f32, f32, f32) {
    let nw = even(geom.width.clamp(160.0, 240.0));
    let nh = even(geom.height.clamp(28.0, 44.0));
    match mode {
        NotchMode::Idle => (nw, nh, 10.0),
        NotchMode::Hover => (even((nw + 148.0).max(340.0)), nh + 46.0, 18.0),
        NotchMode::Captured => match density {
            // Sideways Dynamic Island wings — zero vertical drop below the menu bar!
            HudDensity::Compact => (nw + 256.0, nh.max(34.0), 12.0),
            // Expanded pop-out tray dropping smoothly below the hardware camera housing.
            HudDensity::Standard => (even((nw + 260.0).max(452.0)), nh + 78.0, 20.0),
        },
        NotchMode::NoteComposer => (even((nw + 272.0).max(464.0)), nh + 108.0, 20.0),
        NotchMode::Toast { .. } => (even((nw + 128.0).max(320.0)), nh + 40.0, 18.0),
    }
}

fn capture_subtitle(dims: (u32, u32), app: Option<&String>) -> String {
    let dim_str = if dims.0 > 0 {
        format!("{}×{}", dims.0, dims.1)
    } else {
        String::new()
    };
    match (app, dim_str.is_empty()) {
        (Some(a), false) if !a.is_empty() => format!("{dim_str} · {a}"),
        (Some(a), true) if !a.is_empty() => a.clone(),
        (_, false) => dim_str,
        _ => "Ready to paste".into(),
    }
}

/// Renders the authentic MacBook Notch pop-out shell + webcam-safe content.
fn notch_popout_view(s: &NotchState) -> El {
    // Hardware notch housing is always pitch-black (#000000) so it melts invisibly
    // into the physical MacBook bezel; interior buttons use Blurb's crisp dark hardware palette.
    let p = ThemePreset::Charcoal.palette();
    let ty = TypeScale::for_font(s.font);
    let nw = even(s.geom.width.clamp(160.0, 240.0));
    let nh = even(s.geom.height.clamp(28.0, 44.0));
    let (w, h, r_bot) = notch_popout_dimensions(&s.mode, s.density, s.geom);

    let k_capture = s.keybinds.display(BindSlot::Capture);
    let k_note = s.keybinds.display(BindSlot::HudNote);
    let k_todo = s.keybinds.display(BindSlot::HudTodo);
    let k_ann = s.keybinds.display(BindSlot::HudAnnotate);

    let swap = Transition::opacity()
        .combined(Transition::offset(0.0, -6.0))
        .combined(Transition::scale(0.97));

    let inner: El = match &s.mode {
        NotchMode::Idle => el().key("notch-idle").w_full().h_full(),
        NotchMode::Hover => col()
            .key("notch-hover")
            .w_full()
            .h_full()
            .transition(swap)
            .child(
                row()
                    .w_full()
                    .h(nh)
                    .px(14.0)
                    .center_y()
                    .child(
                        row()
                            .grow(1.0)
                            .center_y()
                            .child(text("Blurb").font(ty.label).color(p.text)),
                    )
                    .child(el().w(nw).h(1.0))
                    .child(
                        row()
                            .grow(1.0)
                            .justify_end()
                            .center_y()
                            .child(keycap(&k_capture, p, ty)),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .grow(1.0)
                    .px(10.0)
                    .pb(8.0)
                    .gap(4.0)
                    .center()
                    .child(hover_segment("btn-snap", "Snap", p, ty, |s, _| {
                        trigger_screen_capture(&s.handles)
                    }))
                    .child(v_seam(p, 16.0))
                    .child(hover_segment("btn-note", "Note", p, ty, |s, _| {
                        s.enter_note_composer(false);
                    }))
                    .child(v_seam(p, 16.0))
                    .child(hover_segment("btn-inbox", "Inbox", p, ty, |s, _| {
                        open_inbox(&s.handles);
                    })),
            ),
        // Compact + Notch: sleek sideways Dynamic Island wings at exact menu-bar height!
        NotchMode::Captured if s.density == HudDensity::Compact => row()
            .key("notch-captured-compact")
            .w_full()
            .h_full()
            .px(12.0)
            .center_y()
            .transition(swap)
            .child(
                row()
                    .grow(1.0)
                    .center_y()
                    .gap(8.0)
                    .child(thumb_frame(
                        s.last_thumb.as_ref(),
                        s.last_capture_path.is_some(),
                        s.dragging_thumb,
                        26.0,
                        19.0,
                        p,
                        ty,
                    ))
                    .child(
                        text(if s.dragging_thumb { "Drop" } else { "Copied" })
                            .font(ty.label)
                            .color(if s.dragging_thumb { p.primary_top } else { p.text }),
                    ),
            )
            // Physical camera housing clearance in dead center
            .child(el().w(nw).h(1.0))
            .child(
                row()
                    .grow(1.0)
                    .justify_end()
                    .center_y()
                    .gap(5.0)
                    .child(style_primary_btn(
                        row()
                            .key("cap-c-note")
                            .hit()
                            .role("button")
                            .label("Add Note")
                            .size(22.0, 22.0)
                            .center()
                            .press_scale(0.94)
                            .on_press(|s: &mut NotchState| s.enter_note_composer(true))
                            .child(text(k_note.clone()).font(ty.small).color(p.primary_text)),
                        p,
                    ))
                    .child(style_tactile_btn(
                        row()
                            .key("cap-c-todo")
                            .hit()
                            .role("button")
                            .label("Add to To-Dos")
                            .size(22.0, 22.0)
                            .center()
                            .press_scale(0.94)
                            .on_press(|s: &mut NotchState| {
                                if let Some(id) = s.last_capture_id {
                                    s.open_todos = promote_capture_to_todo(&s.handles, id);
                                    s.show_toast("Added to To-Dos", false, 1.8);
                                }
                            })
                            .child(text(k_todo.clone()).font(ty.small).color(p.text)),
                        p,
                    ))
                    .child(style_tactile_btn(
                        row()
                            .key("cap-c-annotate")
                            .hit()
                            .role("button")
                            .label("Annotate")
                            .size(22.0, 22.0)
                            .center()
                            .press_scale(0.94)
                            .on_press(|s: &mut NotchState| {
                                if let Some(id) = s.last_capture_id {
                                    open_annotate_for_id(&s.handles, id);
                                    s.collapse_to_idle();
                                }
                            })
                            .child(text(k_ann.clone()).font(ty.small).color(p.text)),
                        p,
                    ))
                    .child(
                        row()
                            .key("cap-c-dismiss")
                            .hit()
                            .role("button")
                            .size(20.0, 22.0)
                            .center()
                            .radius(4.5)
                            .hover(p.surface_hover)
                            .on_press(|s: &mut NotchState| s.collapse_to_idle())
                            .child(icon_close(10.0, p.text_muted)),
                    ),
            ),
        // Standard + Notch: top status wings flanking camera + smooth drop-down action tray below!
        NotchMode::Captured => {
            let dim_only = if s.last_capture_dims.0 > 0 {
                format!("{}×{}", s.last_capture_dims.0, s.last_capture_dims.1)
            } else {
                String::new()
            };
            let tray_sub = s
                .last_capture_app
                .as_deref()
                .filter(|a| !a.is_empty())
                .map(|a| format!("Captured from {a}"))
                .unwrap_or_else(|| "Ready to paste".into());

            col()
                .key("notch-captured")
                .w_full()
                .h_full()
                .transition(swap)
                .child(
                    row()
                        .w_full()
                        .h(nh)
                        .px(16.0)
                        .center_y()
                        .child(
                            row()
                                .grow(1.0)
                                .center_y()
                                .child(
                                    text(if s.dragging_thumb {
                                        "Drop anywhere"
                                    } else {
                                        "Copied"
                                    })
                                    .font(ty.label)
                                    .color(if s.dragging_thumb { p.primary_top } else { p.text }),
                                ),
                        )
                        // Center webcam clearance
                        .child(el().w(nw).h(1.0))
                        .child(
                            row()
                                .grow(1.0)
                                .justify_end()
                                .center_y()
                                .gap(6.0)
                                .child(text(dim_only).font(ty.meta).color(p.text_muted))
                                .child(
                                    row()
                                        .key("cap-dismiss")
                                        .hit()
                                        .role("button")
                                        .size(20.0, 20.0)
                                        .center()
                                        .radius(4.5)
                                        .hover(p.surface_hover)
                                        .on_press(|s: &mut NotchState| s.collapse_to_idle())
                                        .child(icon_close(10.0, p.text_muted)),
                                ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .grow(1.0)
                        .px(16.0)
                        .pt(4.0)
                        .pb(14.0)
                        .gap(14.0)
                        .center_y()
                        .child(thumb_frame(
                            s.last_thumb.as_ref(),
                            s.last_capture_path.is_some(),
                            s.dragging_thumb,
                            72.0,
                            52.0,
                            p,
                            ty,
                        ))
                        .child(
                            col()
                                .grow(1.0)
                                .h_fit()
                                .items_center()
                                .justify_center()
                                .gap(8.0)
                                .child(
                                    text(tray_sub)
                                        .font(ty.meta)
                                        .color(p.text_secondary)
                                        .truncate(),
                                )
                                .child(
                                    row()
                                        .gap(7.0)
                                        .center()
                                        .child(style_primary_btn(
                                            row()
                                                .key("cap-add-note")
                                                .hit()
                                                .role("button")
                                                .h(26.0)
                                                .px(10.0)
                                                .gap(5.0)
                                                .center()
                                                .press_scale(0.97)
                                                .on_press(|s: &mut NotchState| {
                                                    s.enter_note_composer(true)
                                                })
                                                .child(
                                                    text("Note")
                                                        .font(ty.small)
                                                        .color(p.primary_text),
                                                )
                                                .child(
                                                    text(k_note.clone())
                                                        .font(ty.small)
                                                        .color(p.primary_text.alpha(0.72)),
                                                ),
                                            p,
                                        ))
                                        .child(style_tactile_btn(
                                            row()
                                                .key("cap-todo")
                                                .hit()
                                                .role("button")
                                                .h(26.0)
                                                .px(10.0)
                                                .gap(5.0)
                                                .center()
                                                .press_scale(0.97)
                                                .on_press(|s: &mut NotchState| {
                                                    if let Some(id) = s.last_capture_id {
                                                        s.open_todos = promote_capture_to_todo(
                                                            &s.handles, id,
                                                        );
                                                        s.show_toast("Added to To-Dos", false, 1.8);
                                                    }
                                                })
                                                .child(text("To-Do").font(ty.small).color(p.text))
                                                .child(
                                                    text(k_todo.clone()).font(ty.small).color(p.text_muted),
                                                ),
                                            p,
                                        ))
                                        .child(style_tactile_btn(
                                            row()
                                                .key("cap-annotate")
                                                .hit()
                                                .role("button")
                                                .h(26.0)
                                                .px(10.0)
                                                .gap(5.0)
                                                .center()
                                                .press_scale(0.97)
                                                .on_press(|s: &mut NotchState| {
                                                    if let Some(id) = s.last_capture_id {
                                                        open_annotate_for_id(&s.handles, id);
                                                        s.collapse_to_idle();
                                                    }
                                                })
                                                .child(
                                                    text("Annotate").font(ty.small).color(p.text),
                                                )
                                                .child(
                                                    text(k_ann.clone()).font(ty.small).color(p.text_muted),
                                                ),
                                            p,
                                        )),
                                ),
                        ),
                )
        }
        NotchMode::NoteComposer => {
            let has_snap = s.last_capture_id.is_some();
            let title = if has_snap { "Add Note" } else { "Quick Note" };
            let placeholder = if has_snap {
                "Add a note for this capture..."
            } else {
                "Add a quick note..."
            };
            let input_field = text_input(&s.note_input, ty.body)
                .key("notch-note-input")
                .label("Note")
                .single_line()
                .w_full()
                .shrink()
                .min_w(0.0)
                .color(p.text)
                .placeholder(placeholder, p.text_muted)
                .on_edit(|s: &mut NotchState| &mut s.note_input)
                .on_input_key(|s: &mut NotchState, ev: &KeyEvent, _tx: &mut Tx| {
                    if ev.key == Key::Escape {
                        s.collapse_to_idle();
                        return true;
                    }
                    false
                })
                .on_submit(submit_notch_note);

            let mut input_row = row().w_full().px(16.0).pt(6.0).gap(12.0).center_y();
            if has_snap {
                input_row = input_row.child(thumb_frame(
                    s.last_thumb.as_ref(),
                    s.last_capture_path.is_some(),
                    s.dragging_thumb,
                    62.0,
                    44.0,
                    p,
                    ty,
                ));
            }
            input_row = input_row.child(
                row()
                    .key("note-input-box")
                    .hit()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .h(36.0)
                    .px(11.0)
                    .center_y()
                    .radius(R_CARD - 1.0)
                    .continuous_corners()
                    .fill(p.well)
                    .border(1.0, p.border_strong)
                    .box_shadow(inset_recess(p))
                    .child(input_field),
            );

            col()
                .key("notch-note")
                .w_full()
                .h_full()
                .transition(swap)
                .child(
                    row()
                        .w_full()
                        .h(nh)
                        .px(16.0)
                        .center_y()
                        .child(
                            row()
                                .grow(1.0)
                                .center_y()
                                .child(text(title).font(ty.label).color(p.text)),
                        )
                        .child(el().w(nw).h(1.0))
                        .child(
                            row()
                                .grow(1.0)
                                .justify_end()
                                .center_y()
                                .child(keycap("Esc", p, ty)),
                        ),
                )
                .child(input_row)
                .child(spacer())
                .child(
                    row()
                        .w_full()
                        .px(16.0)
                        .pb(12.0)
                        .center_y()
                        .gap(8.0)
                        .child(spacer())
                        .child(
                            row()
                                .key("note-cancel")
                                .hit()
                                .role("button")
                                .h(26.0)
                                .px(10.0)
                                .center()
                                .radius(R_CTRL)
                                .continuous_corners()
                                .hover(p.surface_hover)
                                .on_press(|s: &mut NotchState| s.collapse_to_idle())
                                .child(text("Cancel").font(ty.label).color(p.text_secondary)),
                        )
                        .child(style_primary_btn(
                            row()
                                .key("note-save")
                                .hit()
                                .role("button")
                                .h(26.0)
                                .px(13.0)
                                .center()
                                .press_scale(0.97)
                                .on_press(submit_notch_note)
                                .child(text("Save").font(ty.label).color(p.primary_text)),
                            p,
                        )),
                )
        }
        NotchMode::Toast { message, .. } => col()
            .key("notch-toast")
            .w_full()
            .h_full()
            .transition(swap)
            .child(el().w_full().h(nh))
            .child(
                row()
                    .w_full()
                    .grow(1.0)
                    .px(18.0)
                    .pb(6.0)
                    .center()
                    .child(
                        text(message.clone())
                            .font(ty.body_medium)
                            .color(p.text)
                            .truncate(),
                    ),
            ),
    };

    let body = el()
        .key("notch-body")
        .hit()
        .size(w, h)
        .corners([0.0, 0.0, r_bot, r_bot])
        .continuous_corners()
        .clip_corners([0.0, 0.0, r_bot, r_bot])
        .fill(Color::BLACK)
        .border_sides([0.0, 1.0, 1.0, 1.0], Color::WHITE.alpha(0.08))
        .motion(SPRING_NOTCH)
        .box_shadow(Shadow::core_animation(0.0, 10.0, 24.0, Color::BLACK.alpha(0.45)))
        .child(inner);

    let notch_unit = row()
        .key("notch-shell")
        .items_start()
        .scale(pop_recoil_scale(s.pop_progress))
        .motion(SPRING_NOTCH)
        .on_hover_change(|s: &mut NotchState, hovered: bool, _| {
            s.hovered = hovered;
            match s.mode {
                NotchMode::Idle if hovered => s.mode = NotchMode::Hover,
                NotchMode::Hover if !hovered => s.mode = NotchMode::Idle,
                NotchMode::Captured => {
                    if hovered || s.dragging_thumb {
                        s.cancel_auto_hide();
                    } else if s.auto_hide_secs > 0 {
                        s.schedule_auto_hide(s.auto_hide_secs as f64);
                    }
                }
                _ => {}
            }
        })
        .child(notch_ear(true))
        .child(body)
        .child(notch_ear(false));

    let mut root = el()
        .key("notch-canvas")
        .w_full()
        .h_full()
        .child(col().w_full().h_full().items_center().child(notch_unit));
    if let Some(pop) = bubble_pop_layer(s, p) {
        root = root.child(pop);
    }
    root
}

/// Floating bottom-center matte hardware pill.
fn floating_pill_view(s: &NotchState) -> El {
    let p = s.theme.palette();
    let ty = TypeScale::for_font(s.font);
    let (w, h) = notch_dimensions(&s.mode, s.density);
    let k_capture = s.keybinds.display(BindSlot::Capture);
    let k_note = s.keybinds.display(BindSlot::HudNote);
    let k_todo = s.keybinds.display(BindSlot::HudTodo);
    let k_ann = s.keybinds.display(BindSlot::HudAnnotate);

    let swap = Transition::opacity()
        .combined(Transition::scale(0.98))
        .combined(Transition::offset(0.0, 3.0));

    let inner: El = match &s.mode {
        NotchMode::Idle => row()
            .key("mode-idle")
            .w_full()
            .h_full()
            .px(12.0)
            .gap(8.0)
            .center()
            .transition(swap)
            .child(text("Blurb").font(ty.body_medium).color(p.text))
            .child(keycap(&k_capture, p, ty)),
        NotchMode::Hover => row()
            .key("mode-hover")
            .w_full()
            .h_full()
            .padding(4.0)
            .gap(4.0)
            .center()
            .transition(swap)
            .child(hover_segment("btn-snap", "Snap", p, ty, |s, _| {
                trigger_screen_capture(&s.handles)
            }))
            .child(v_seam(p, 16.0))
            .child(hover_segment("btn-note", "Note", p, ty, |s, _| {
                s.enter_note_composer(false);
            }))
            .child(v_seam(p, 16.0))
            .child(hover_segment("btn-inbox", "Inbox", p, ty, |s, _| {
                open_inbox(&s.handles);
            })),
        NotchMode::Captured if s.density == HudDensity::Compact => row()
            .key("mode-captured-compact")
            .w_full()
            .h_full()
            .px(10.0)
            .gap(10.0)
            .center()
            .transition(swap)
            .child(thumb_frame(
                s.last_thumb.as_ref(),
                s.last_capture_path.is_some(),
                s.dragging_thumb,
                32.0,
                24.0,
                p,
                ty,
            ))
            .child(
                text(if s.dragging_thumb { "Drop" } else { "Copied" })
                    .font(ty.body_medium)
                    .color(if s.dragging_thumb { p.primary_top } else { p.text }),
            )
            .child(v_seam(p, 16.0))
            .child(
                row()
                    .gap(5.0)
                    .center()
                    .child(style_primary_btn(
                        row()
                            .key("cap-c-note")
                            .hit()
                            .role("button")
                            .label("Add Note")
                            .size(24.0, 24.0)
                            .center()
                            .press_scale(0.95)
                            .on_press(|s: &mut NotchState| s.enter_note_composer(true))
                            .child(text(k_note.clone()).font(ty.small).color(p.primary_text)),
                        p,
                    ))
                    .child(style_tactile_btn(
                        row()
                            .key("cap-c-todo")
                            .hit()
                            .role("button")
                            .label("Add to To-Dos")
                            .size(24.0, 24.0)
                            .center()
                            .press_scale(0.95)
                            .on_press(|s: &mut NotchState| {
                                if let Some(id) = s.last_capture_id {
                                    s.open_todos = promote_capture_to_todo(&s.handles, id);
                                    s.show_toast("Added to To-Dos", false, 1.8);
                                }
                            })
                            .child(text(k_todo.clone()).font(ty.small).color(p.text)),
                        p,
                    ))
                    .child(style_tactile_btn(
                        row()
                            .key("cap-c-annotate")
                            .hit()
                            .role("button")
                            .label("Annotate")
                            .size(24.0, 24.0)
                            .center()
                            .press_scale(0.95)
                            .on_press(|s: &mut NotchState| {
                                if let Some(id) = s.last_capture_id {
                                    open_annotate_for_id(&s.handles, id);
                                    s.collapse_to_idle();
                                }
                            })
                            .child(text(k_ann.clone()).font(ty.small).color(p.text)),
                        p,
                    )),
            )
            .child(
                row()
                    .key("cap-c-dismiss")
                    .hit()
                    .role("button")
                    .size(22.0, 24.0)
                    .center()
                    .radius(4.5)
                    .hover(p.surface_hover)
                    .on_press(|s: &mut NotchState| s.collapse_to_idle())
                    .child(icon_close(10.5, p.text_muted)),
            ),
        NotchMode::Captured => {
            let sub = capture_subtitle(s.last_capture_dims, s.last_capture_app.as_ref());
            row()
                .key("mode-captured")
                .w_full()
                .h_full()
                .px(12.0)
                .gap(12.0)
                .center_y()
                .transition(swap)
                .child(thumb_frame(
                    s.last_thumb.as_ref(),
                    s.last_capture_path.is_some(),
                    s.dragging_thumb,
                    66.0,
                    50.0,
                    p,
                    ty,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .h_fit()
                        .items_center()
                        .justify_center()
                        .gap(7.0)
                        .child(
                            row()
                                .w_full()
                                .gap(7.0)
                                .center()
                                .child(text("Copied").font(ty.body_medium).color(p.text))
                                .child(
                                    text(sub)
                                        .font(ty.meta)
                                        .color(p.text_muted)
                                        .truncate(),
                                ),
                        )
                        .child(
                            row()
                                .gap(6.0)
                                .center()
                                .child(style_primary_btn(
                                    row()
                                        .key("cap-add-note")
                                        .hit()
                                        .role("button")
                                        .h(25.0)
                                        .px(9.0)
                                        .gap(5.0)
                                        .center()
                                        .press_scale(0.97)
                                        .on_press(|s: &mut NotchState| s.enter_note_composer(true))
                                        .child(
                                            text("Note")
                                                .font(ty.small)
                                                .color(p.primary_text),
                                        )
                                        .child(
                                            text(k_note)
                                                .font(ty.small)
                                                .color(p.primary_text.alpha(0.72)),
                                        ),
                                    p,
                                ))
                                .child(style_tactile_btn(
                                    row()
                                        .key("cap-todo")
                                        .hit()
                                        .role("button")
                                        .h(25.0)
                                        .px(9.0)
                                        .gap(5.0)
                                        .center()
                                        .press_scale(0.97)
                                        .on_press(|s: &mut NotchState| {
                                            if let Some(id) = s.last_capture_id {
                                                s.open_todos =
                                                    promote_capture_to_todo(&s.handles, id);
                                                s.show_toast("Added to To-Dos", false, 1.8);
                                            }
                                        })
                                        .child(text("To-Do").font(ty.small).color(p.text))
                                        .child(text(k_todo).font(ty.small).color(p.text_muted)),
                                    p,
                                ))
                                .child(style_tactile_btn(
                                    row()
                                        .key("cap-annotate")
                                        .hit()
                                        .role("button")
                                        .h(25.0)
                                        .px(9.0)
                                        .gap(5.0)
                                        .center()
                                        .press_scale(0.97)
                                        .on_press(|s: &mut NotchState| {
                                            if let Some(id) = s.last_capture_id {
                                                open_annotate_for_id(&s.handles, id);
                                                s.collapse_to_idle();
                                            }
                                        })
                                        .child(text("Annotate").font(ty.small).color(p.text))
                                        .child(text(k_ann).font(ty.small).color(p.text_muted)),
                                    p,
                                )),
                        ),
                )
                .child(
                    row()
                        .key("cap-dismiss")
                        .hit()
                        .role("button")
                        .size(24.0, 24.0)
                        .center()
                        .radius(R_CTRL)
                        .hover(p.surface_hover)
                        .on_press(|s: &mut NotchState| s.collapse_to_idle())
                        .child(icon_close(10.5, p.text_muted)),
                )
        }
        NotchMode::NoteComposer => {
            let has_snap = s.last_capture_id.is_some();
            let placeholder = if has_snap {
                "Add a note for this capture..."
            } else {
                "Add a quick note..."
            };
            let input_field = text_input(&s.note_input, ty.body)
                .key("notch-note-input")
                .label("Note")
                .single_line()
                .w_full()
                .shrink()
                .min_w(0.0)
                .color(p.text)
                .placeholder(placeholder, p.text_muted)
                .on_edit(|s: &mut NotchState| &mut s.note_input)
                .on_input_key(|s: &mut NotchState, ev: &KeyEvent, _tx: &mut Tx| {
                    if ev.key == Key::Escape {
                        s.collapse_to_idle();
                        return true;
                    }
                    false
                })
                .on_submit(submit_notch_note);

            let mut top_row = row().w_full().px(14.0).pt(14.0).gap(12.0).center_y();
            if has_snap {
                top_row = top_row.child(thumb_frame(
                    s.last_thumb.as_ref(),
                    s.last_capture_path.is_some(),
                    s.dragging_thumb,
                    64.0,
                    46.0,
                    p,
                    ty,
                ));
            }
            top_row = top_row.child(
                row()
                    .key("note-input-box")
                    .hit()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .h(36.0)
                    .px(11.0)
                    .center_y()
                    .radius(R_CARD - 1.0)
                    .continuous_corners()
                    .fill(p.well)
                    .border(1.0, p.border_strong)
                    .box_shadow(inset_recess(p))
                    .child(input_field),
            );

            let footer = row()
                .w_full()
                .px(14.0)
                .py(9.0)
                .center_y()
                .gap(8.0)
                .child(spacer())
                .child(
                    row()
                        .key("note-cancel")
                        .hit()
                        .role("button")
                        .h(26.0)
                        .px(10.0)
                        .center()
                        .radius(R_CTRL)
                        .continuous_corners()
                        .hover(p.surface_hover)
                        .on_press(|s: &mut NotchState| s.collapse_to_idle())
                        .child(text("Cancel").font(ty.label).color(p.text_secondary)),
                )
                .child(style_primary_btn(
                    row()
                        .key("note-save")
                        .hit()
                        .role("button")
                        .h(26.0)
                        .px(13.0)
                        .center()
                        .press_scale(0.97)
                        .on_press(submit_notch_note)
                        .child(text("Save").font(ty.label).color(p.primary_text)),
                    p,
                ));

            col()
                .key("mode-note")
                .w_full()
                .h_full()
                .justify_between()
                .transition(swap)
                .child(top_row)
                .child(col().w_full().child(h_seam(p)).child(footer))
        }
        NotchMode::Toast { message, .. } => row()
            .key("mode-toast")
            .w_full()
            .h_full()
            .px(14.0)
            .center()
            .transition(swap)
            .child(
                text(message.clone())
                    .font(ty.body_medium)
                    .color(p.text)
                    .truncate(),
            ),
    };

    let chassis = el()
        .key("notch-chassis")
        .w_full()
        .h_full()
        .radius(R_FRAME)
        .continuous_corners()
        .clip_rounded(R_FRAME)
        .fill(p.panel_translucent)
        .gradient(p.panel_top.alpha(0.96), p.panel_bot.alpha(0.96))
        .border_gradient(1.0, p.border_top, p.border_bot)
        .box_shadow(inset_top_light(p))
        .motion(SPRING_NOTCH)
        .child(inner);

    let shell = el()
        .key("notch-shell")
        .hit()
        .size(w, h)
        .radius(R_FRAME)
        .continuous_corners()
        .scale(pop_recoil_scale(s.pop_progress))
        .motion(SPRING_NOTCH)
        .box_shadow(chassis_shadow_contact(p))
        .box_shadow(chassis_shadow_ambient(p))
        .system_material(SystemMaterial::Popover)
        .on_hover_change(|s: &mut NotchState, hovered: bool, _| {
            s.hovered = hovered;
            match s.mode {
                NotchMode::Idle if hovered => s.mode = NotchMode::Hover,
                NotchMode::Hover if !hovered => s.mode = NotchMode::Idle,
                NotchMode::Captured => {
                    if hovered || s.dragging_thumb {
                        s.cancel_auto_hide();
                    } else if s.auto_hide_secs > 0 {
                        s.schedule_auto_hide(s.auto_hide_secs as f64);
                    }
                }
                _ => {}
            }
        })
        .child(chassis);

    let canvas = col().w_full().h_full().items_center();
    let placed = match s.position {
        HudPosition::Top => canvas.pt(8.0).child(shell),
        HudPosition::Bottom | HudPosition::Notch => canvas.justify_end().pb(16.0).child(shell),
    };
    let mut root = el().key("notch-canvas").w_full().h_full().child(placed);
    if let Some(pop) = bubble_pop_layer(s, p) {
        root = root.child(pop);
    }
    root
}

pub fn notch_view(s: &NotchState, _cx: &mut Cx<NotchState>) -> El {
    match s.position {
        HudPosition::Notch => notch_popout_view(s),
        HudPosition::Bottom | HudPosition::Top => floating_pill_view(s),
    }
}

/// Headless `--snap` scene wrapper matching either the floating bottom/top pill or
/// a realistic macOS top menu bar + physical MacBook camera notch backdrop.
pub fn notch_scene_backdrop(notch: El, theme: ThemePreset, position: HudPosition, geom: NotchGeometry) -> El {
    let p = theme.palette();
    let ty = TypeScale::for_font(FontPreset::GeistSf);
    let mut root = el()
        .w_full()
        .h_full()
        .fill(p.bg_bot)
        .gradient(p.bg_top, p.bg_bot)
        .child(grain_overlay(p));

    if matches!(position, HudPosition::Notch | HudPosition::Top) {
        // Subtle simulated macOS menu bar at y = 0 so Notch pop-out flush attachment is crystal clear.
        let menubar = row()
            .pin(Some(0.0), Some(0.0), Some(0.0), None)
            .h(geom.height)
            .px(16.0)
            .center_y()
            .fill(Color::BLACK.alpha(0.32))
            .border_sides([0.0, 0.0, 1.0, 0.0], Color::WHITE.alpha(0.07))
            .child(
                row()
                    .gap(14.0)
                    .center_y()
                    .child(text("").font(ty.label).color(Color::WHITE.alpha(0.82)))
                    .child(text("Blurb").font(ty.label).color(Color::WHITE.alpha(0.82)))
                    .child(text("File").font(ty.meta).color(Color::WHITE.alpha(0.55)))
                    .child(text("Edit").font(ty.meta).color(Color::WHITE.alpha(0.55))),
            )
            .child(spacer())
            .child(
                row()
                    .gap(10.0)
                    .center_y()
                    .child(text("Wi-Fi").font(ty.meta).color(Color::WHITE.alpha(0.55)))
                    .child(text("9:41 AM").font(ty.meta).color(Color::WHITE.alpha(0.75))),
            );
        root = root.child(menubar);
    }

    root.child(col().w_full().h_full().child(notch))
}
