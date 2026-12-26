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
    Color, Cursor, Cx, DragItem, DragOutcome, DragPayload, El, Key, KeyEvent, Live,
    PayloadDragOutcome, PayloadHover, Pixels, Shadow, Spring, SpringPair, SurfaceFit,
    SystemMaterial, TextEdit, Transition, Tx, Vec2, col, el, row, spacer, text, text_input,
};

use crate::model::{BindSlot, FontPreset, HudDensity, HudFinish, HudPosition, Keybinds, NotchGeometry};
use crate::sound::{TactileCue, trigger};
use crate::ui::actions::{
    SharedHandles, open_annotate_for_id, open_inbox, pin_capture_path, promote_capture_to_todo,
    save_note_from_notch, trigger_screen_capture,
};
use crate::ui::icons::icon_close;
use crate::ui::materials::{finish_bottom_rim, material_layer};
use crate::ui::theme::{
    Palette, R_CARD, R_CTRL, R_FRAME, SPRING_NOTCH, SPRING_SNAPPY, ThemePreset, TypeScale,
    chassis_shadow_ambient, chassis_shadow_contact, grain_overlay, h_seam, inset_recess,
    inset_top_light, keycap, style_primary_btn, style_tactile_btn, v_seam,
};

pub const NOTCH_CANVAS: (f32, f32) = (640.0, 220.0);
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
                                        && !n.pulling_thumb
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
    pub finish: HudFinish,
    pub geom: NotchGeometry,
    pub keybinds: Keybinds,
    pub experimental_pin: bool,
    pub mode: NotchMode,
    pub hovered: bool,
    /// Live element-local pointer coordinates for zero-rebuild GPU shader specular tracking.
    pub pointer: Live<[f32; 2]>,
    pub open_todos: usize,
    pub last_capture_id: Option<u64>,
    pub last_capture_path: Option<String>,
    pub last_capture_dims: (u32, u32),
    pub last_capture_app: Option<String>,
    pub last_thumb: Option<Pixels>,
    /// True during the in-app half-tension pull phase (before the screenshot snaps off to OS drag).
    pub pulling_thumb: bool,
    pub pull_anchor: Option<[f32; 2]>,
    pub pull_delta: [f32; 2],
    /// True while macOS owns the active OS file drag session after pop-off.
    pub dragging_thumb: bool,
    /// `Some(0.0..=1.0)` while the subtle damped bubble-shake recoil is playing.
    pub pop_progress: Option<f32>,
    /// Normalized pull direction `[dx, dy]` so the bubble shake recoils opposite the pull.
    pub pop_dir: [f32; 2],
    /// Amplitude multiplier (`1.0` on pop-off, `0.45` on snap-back cancel).
    pub pop_strength: f32,
    pop_gen: u64,
    /// Monotonic counter bumped on each fresh reveal so Rune plays the full GPU entrance
    /// transition even when re-triggering a preview while already open.
    pub reveal_gen: u64,
    /// `Some(0.0..=1.0)` during the ~650ms thumbnail sheen/flash arrival sweep.
    pub arrive_progress: Option<f32>,
    arrive_gen: u64,
    /// Live GPU arrival ignition pulse (`1.0 -> 0.0`) fed directly into Afterburner & Caustic shaders.
    pub arrive_pulse: Live<f32>,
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
        finish: HudFinish,
        auto_hide_secs: u64,
        geom: NotchGeometry,
        keybinds: Keybinds,
        experimental_pin: bool,
        handles: Arc<OnceLock<SharedHandles>>,
    ) -> Self {
        let timer = Some(AutoHideTimer::new(handles.clone()));
        Self {
            theme,
            font,
            position,
            density,
            finish,
            geom,
            keybinds,
            experimental_pin,
            mode: NotchMode::Idle,
            hovered: false,
            pointer: Live::new([NOTCH_CANVAS.0 * 0.5, 0.0]),
            open_todos,
            last_capture_id: None,
            last_capture_path: None,
            last_capture_dims: (0, 0),
            last_capture_app: None,
            last_thumb: None,
            pulling_thumb: false,
            pull_anchor: None,
            pull_delta: [0.0, 0.0],
            dragging_thumb: false,
            pop_progress: None,
            pop_dir: [0.0, 1.0],
            pop_strength: 1.0,
            pop_gen: 0,
            reveal_gen: 0,
            arrive_progress: None,
            arrive_gen: 0,
            arrive_pulse: Live::new(0.0),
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
            finish: HudFinish::Clean,
            geom,
            keybinds,
            experimental_pin: false,
            mode: NotchMode::Idle,
            hovered: false,
            pointer: Live::new([NOTCH_CANVAS.0 * 0.5, 0.0]),
            open_todos,
            last_capture_id: None,
            last_capture_path: None,
            last_capture_dims: (0, 0),
            last_capture_app: None,
            last_thumb: None,
            pulling_thumb: false,
            pull_anchor: None,
            pull_delta: [0.0, 0.0],
            dragging_thumb: false,
            pop_progress: None,
            pop_dir: [0.0, 1.0],
            pop_strength: 1.0,
            pop_gen: 0,
            reveal_gen: 0,
            arrive_progress: None,
            arrive_gen: 0,
            arrive_pulse: Live::new(0.0),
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
        self.pulling_thumb = false;
        self.pull_anchor = None;
        self.pull_delta = [0.0, 0.0];
        self.dragging_thumb = false;
        self.note_input = TextEdit::new("");
        self.note_input.focused = true;
        self.reveal_gen = self.reveal_gen.wrapping_add(1);
        self.mode = NotchMode::NoteComposer;
        self.cancel_auto_hide();
        if let Some(h) = self.handles.get() {
            h.notch.request_keys();
        }
    }

    pub fn collapse_to_idle(&mut self) {
        self.note_input.focused = false;
        self.pulling_thumb = false;
        self.pull_anchor = None;
        self.pull_delta = [0.0, 0.0];
        self.dragging_thumb = false;
        self.pop_progress = None;
        self.arrive_progress = None;
        self.arrive_gen = self.arrive_gen.wrapping_add(1);
        self.arrive_pulse.set(0.0);
        self.mode = NotchMode::Idle;
        self.cancel_auto_hide();
        if let Some(h) = self.handles.get() {
            h.notch.release_keys();
            h.notch.fade_out(Duration::from_millis(160));
        }
    }

    /// Launches a crisp 650ms arrival sequence when a screenshot lands:
    /// - Bumps `reveal_gen` so Rune's native `animate_reveal` + `Transition` plays a silky
    ///   120Hz scale + offset + blur + opacity spring entrance (never fighting manual matrices!)
    /// - Drives `arrive_pulse` (`Live<f32>`) directly on the GPU for Afterburner/Caustic ignition
    ///   shockwaves with ZERO `tx.instant()` interference
    /// - Exits completely to 0% idle CPU/GPU after 650ms.
    pub fn trigger_capture_arrival(&mut self) {
        self.reveal_gen = self.reveal_gen.wrapping_add(1);
        self.arrive_gen = self.arrive_gen.wrapping_add(1);
        let burst_gen = self.arrive_gen;
        self.arrive_progress = Some(0.0);
        self.arrive_pulse.set(1.0);
        let pulse_live = self.arrive_pulse.clone();
        let handles = self.handles.clone();
        std::thread::spawn(move || {
            const DURATION_SECS: f32 = 0.65;
            let start = Instant::now();
            loop {
                std::thread::sleep(Duration::from_millis(12));
                let t = (start.elapsed().as_secs_f32() / DURATION_SECS).min(1.0);
                let done = t >= 1.0;
                // Update GPU ignition uniform atomically via `Live<f32>` (zero view rebuild / zero spring conflict)
                let pulse = if done { 0.0 } else { (1.0 - t).powi(2) };
                pulse_live.set(pulse);
                let Some(h) = handles.get() else { break };
                h.notch.update(move |n, _| {
                    if n.arrive_gen == burst_gen {
                        n.arrive_progress = if done { None } else { Some(t) };
                    }
                });
                if done {
                    break;
                }
            }
        });
    }

    /// Launches a crisp 360ms 60fps damped bubble-shake recoil (zero idle CPU after completion).
    pub fn trigger_bubble_shake(&mut self, dir: [f32; 2], strength: f32) {
        self.pop_gen = self.pop_gen.wrapping_add(1);
        let burst_gen = self.pop_gen;
        let len = dir[0].hypot(dir[1]);
        self.pop_dir = if len > 0.01 {
            [dir[0] / len, dir[1] / len]
        } else {
            [0.0, 1.0]
        };
        self.pop_strength = strength.clamp(0.2, 1.2);
        self.pop_progress = Some(0.0);
        let handles = self.handles.clone();
        std::thread::spawn(move || {
            const DURATION_SECS: f32 = 0.36;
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

    pub fn on_thumb_pull_start(&mut self, tx: &Tx) {
        self.pulling_thumb = true;
        self.pull_anchor = tx.active_app_drag().and_then(|d| d.pointer());
        self.pull_delta = [0.0, 0.0];
        self.cancel_auto_hide();
    }

    /// Tracks half-tension pull distance and pops off into a native OS drag once tension crosses threshold.
    /// Holding `⌥` (Option) while pulling past threshold tears the capture straight off into a Pinned Floating Snap.
    pub fn on_thumb_pull_hover(&mut self, hover: &PayloadHover, tx: &mut Tx) {
        if !self.pulling_thumb {
            return;
        }
        const POP_THRESHOLD: f32 = 34.0;
        if let Some(pt) = hover.point() {
            let anchor = *self
                .pull_anchor
                .get_or_insert([pt.window_x, pt.window_y]);
            let dx = pt.window_x - anchor[0];
            let dy = pt.window_y - anchor[1];
            self.pull_delta = [dx, dy];
            if dx.hypot(dy) >= POP_THRESHOLD
                && let Some(path) = self.last_capture_path.as_deref().filter(|p| !p.is_empty())
            {
                self.pop_dir = [dx, dy];
                if self.experimental_pin && tx.mods().alt {
                    self.pulling_thumb = false;
                    self.pull_anchor = None;
                    self.pull_delta = [0.0, 0.0];
                    tx.cancel_pointer();
                    self.trigger_bubble_shake([dx, dy], 1.0);
                    self.pin_latest_capture(tx);
                } else {
                    trigger(tx, TactileCue::PopOff);
                    tx.handoff_drag_out(DragItem::new().file(path));
                }
            }
        } else if hover.left()
            && let Some(path) = self.last_capture_path.as_deref().filter(|p| !p.is_empty())
        {
            self.pop_dir = self.pull_delta;
            if self.experimental_pin && tx.mods().alt {
                self.pulling_thumb = false;
                self.pull_anchor = None;
                self.pull_delta = [0.0, 0.0];
                tx.cancel_pointer();
                self.pin_latest_capture(tx);
            } else {
                trigger(tx, TactileCue::PopOff);
                tx.handoff_drag_out(DragItem::new().file(path));
            }
        }
    }

    pub fn pin_latest_capture(&mut self, tx: &mut Tx) {
        if let Some(path) = self.last_capture_path.clone().filter(|p| !p.is_empty()) {
            trigger(tx, TactileCue::Pin);
            pin_capture_path(
                &self.handles,
                self.last_capture_id,
                path,
                self.last_capture_dims,
            );
            self.collapse_to_idle();
        }
    }

    pub fn on_thumb_pull_end(&mut self, outcome: PayloadDragOutcome) {
        let last_delta = self.pull_delta;
        self.pulling_thumb = false;
        self.pull_anchor = None;
        self.pull_delta = [0.0, 0.0];
        if outcome != PayloadDragOutcome::HandedOff {
            if last_delta[0].hypot(last_delta[1]) > 4.0 {
                self.trigger_bubble_shake(last_delta, 0.45);
            }
            if matches!(self.mode, NotchMode::Captured)
                && !self.hovered
                && self.auto_hide_secs > 0
            {
                self.schedule_auto_hide(self.auto_hide_secs as f64);
            }
        }
    }

    pub fn on_thumb_drag_start(&mut self) {
        let dir = if self.pull_delta[0].hypot(self.pull_delta[1]) > 1.0 {
            self.pull_delta
        } else {
            self.pop_dir
        };
        self.pulling_thumb = false;
        self.pull_anchor = None;
        self.pull_delta = [0.0, 0.0];
        self.dragging_thumb = true;
        self.cancel_auto_hide();
        self.trigger_bubble_shake(dir, 1.0);
        if let Some(h) = self.handles.get() {
            h.notch.release_keys();
        }
    }

    pub fn on_thumb_drag_end(&mut self, outcome: DragOutcome) {
        self.dragging_thumb = false;
        if let Some(h) = self.handles.get() {
            h.notch.release_keys();
        }
        match outcome {
            DragOutcome::Copied | DragOutcome::Moved | DragOutcome::Linked => {
                self.show_toast("Dropped capture", false, 1.5);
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
                trigger(tx, TactileCue::Tick);
                s.enter_note_composer(true);
                true
            }
            Key::Text(t) if t.eq_ignore_ascii_case(&s.keybinds.hud_todo) => {
                if let Some(id) = s.last_capture_id {
                    trigger(tx, TactileCue::Check);
                    s.open_todos = promote_capture_to_todo(&s.handles, id);
                    s.show_toast("Added to To-Dos", false, 1.8);
                }
                true
            }
            Key::Text(t) if t.eq_ignore_ascii_case(&s.keybinds.hud_annotate) => {
                if let Some(id) = s.last_capture_id {
                    trigger(tx, TactileCue::Tick);
                    open_annotate_for_id(&s.handles, id);
                    s.collapse_to_idle();
                }
                true
            }
            Key::Text(t) if s.experimental_pin && t.eq_ignore_ascii_case(&s.keybinds.hud_pin) => {
                s.pin_latest_capture(tx);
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

pub fn submit_notch_note(s: &mut NotchState, tx: &mut Tx) {
    let blurb = s.note_input.text.trim().to_owned();
    if blurb.is_empty() {
        s.collapse_to_idle();
        return;
    }
    let attach_id = s.last_capture_id;
    let open_count = save_note_from_notch(&s.handles, attach_id, blurb);
    trigger(tx, TactileCue::Save);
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

#[allow(clippy::too_many_arguments)]
fn thumb_frame(
    thumb: Option<&Pixels>,
    can_drag: bool,
    pulling: bool,
    dragging: bool,
    arrive_t: Option<f32>,
    w: f32,
    h: f32,
    p: Palette,
    ty: TypeScale,
) -> El {
    let active = pulling || dragging;
    // Camera shutter flash veil + diagonal glossy sheen sweep (native `Transition` handles scale/blur/opacity)
    let (flash_alpha, sheen_x) = if let Some(t) = arrive_t {
        let st = ((t - 0.14) / 0.86).clamp(0.0, 1.0);
        let flash = (1.0 - st * 1.9).max(0.0).powi(2) * 0.82;
        let sweep = ((st - 0.10) / 0.72).clamp(0.0, 1.0);
        let sx = if sweep > 0.0 && sweep < 1.0 {
            Some(-w * 0.55 + sweep * (w * 2.1))
        } else {
            None
        };
        (flash, sx)
    } else {
        (0.0, None)
    };

    let mut box_el = el()
        .key("notch-thumb")
        .size(w, h)
        .radius(5.0)
        .continuous_corners()
        .clip_rounded(5.0)
        .fill(p.well)
        .border(
            if flash_alpha > 0.04 { 1.5 } else { 1.0 },
            if flash_alpha > 0.04 {
                Color::WHITE.alpha(0.45 + flash_alpha * 0.55)
            } else {
                p.border
            },
        );

    if can_drag {
        box_el = box_el
            .hit()
            .cursor(if active {
                Cursor::Grabbing
            } else {
                Cursor::Grab
            })
            .hover_scale(1.04)
            .scale(if active { 0.90 } else { 1.0 })
            .opacity(if pulling {
                0.20
            } else if dragging {
                0.28
            } else {
                1.0
            })
            .motion(SPRING_SNAPPY)
            .on_drag_payload(|s: &NotchState| {
                s.last_capture_path
                    .as_deref()
                    .filter(|p| !p.is_empty())
                    .map(|p| DragPayload::new(p.to_owned()))
            })
            .drag_preview_opacity(0.0)
            .on_payload_drag_start(|s: &mut NotchState, _, tx| s.on_thumb_pull_start(tx))
            .on_payload_drag_end(|s: &mut NotchState, outcome, _| s.on_thumb_pull_end(outcome))
            .drag_out(|s: &NotchState| {
                s.last_capture_path
                    .as_deref()
                    .filter(|p| !p.is_empty())
                    .map(|p| DragItem::new().file(p))
            })
            .on_drag_start(|s: &mut NotchState, _| s.on_thumb_drag_start())
            .on_drag_end(|s: &mut NotchState, outcome, _| s.on_thumb_drag_end(outcome));
    }

    let mut result = if let Some(px) = thumb {
        box_el.child(el().w_full().h_full().pixels_fit(px, SurfaceFit::Fill))
    } else {
        box_el
            .center()
            .child(text("PNG").font(ty.small).color(p.text_muted))
    };

    if flash_alpha > 0.01 {
        result = result.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(Color::WHITE.alpha(flash_alpha)),
        );
    }
    if let Some(sx) = sheen_x {
        result = result.child(
            el().absolute(sx, -h * 0.30)
                .size(w * 0.42, h * 1.6)
                .rotate(0.32)
                .linear_gradient(
                    std::f32::consts::FRAC_PI_2,
                    [
                        (0.0, Color::WHITE.alpha(0.0)),
                        (0.5, Color::WHITE.alpha(0.62)),
                        (1.0, Color::WHITE.alpha(0.0)),
                    ],
                ),
        );
    }
    let thumb_reveal = Transition::opacity()
        .combined(Transition::scale(0.74))
        .combined(Transition::blur(3.0))
        .springs(SpringPair::new(Spring::new(0.38, 0.22), Spring::new(0.18, 0.0)));
    result.transition(thumb_reveal)
}

/// Exact thumbnail `(cx, cy, w, h)` in `NOTCH_CANVAS` coordinates so the live half-tension
/// pull preview floats seamlessly out of the thumbnail slot past the notch bezel.
fn thumb_slot_rect(s: &NotchState) -> (f32, f32, f32, f32) {
    let (cw, ch) = NOTCH_CANVAS;
    match s.position {
        HudPosition::Notch => {
            let nh = even(s.geom.height.clamp(28.0, 44.0));
            let (w, h, _) =
                notch_popout_dimensions(&s.mode, s.density, s.geom, s.experimental_pin);
            let left = (cw - w) * 0.5;
            match s.density {
                HudDensity::Compact => (left + 25.0, h * 0.5, 26.0, 19.0),
                HudDensity::Standard => (left + 52.0, nh + 4.0 + (h - nh - 18.0) * 0.5, 72.0, 52.0),
            }
        }
        HudPosition::Top => {
            let (w, h) = notch_dimensions(&s.mode, s.density, s.experimental_pin);
            let left = (cw - w) * 0.5;
            if s.density == HudDensity::Compact {
                (left + 26.0, 8.0 + h * 0.5, 32.0, 24.0)
            } else {
                (left + 45.0, 8.0 + h * 0.5, 66.0, 50.0)
            }
        }
        HudPosition::Bottom => {
            let (w, h) = notch_dimensions(&s.mode, s.density, s.experimental_pin);
            let left = (cw - w) * 0.5;
            let top = ch - 16.0 - h;
            if s.density == HudDensity::Compact {
                (left + 26.0, top + h * 0.5, 32.0, 24.0)
            } else {
                (left + 45.0, top + h * 0.5, 66.0, 50.0)
            }
        }
    }
}

/// Unclipped non-hitting overlay rendering the thumbnail at half-tension resistance as the
/// user pulls it away from the notch (before it snaps cleanly off into a native macOS drag).
pub(crate) fn pull_tension_layer(s: &NotchState, p: Palette) -> Option<El> {
    if !s.pulling_thumb {
        return None;
    }
    let px = s.last_thumb.as_ref()?;
    let (cx, cy, tw, th) = thumb_slot_rect(s);
    let [dx, dy] = s.pull_delta;
    let dist = dx.hypot(dy);
    let tension = (dist / 34.0).clamp(0.0, 1.0);
    // Half-tension rubber resistance: moves at ~48% of pointer travel so it feels taut before pop-off.
    let pull_x = dx * 0.48;
    let pull_y = dy * 0.48;
    let lift_scale = 1.0 + 0.05 * tension;
    let tilt = (dx / 34.0).clamp(-1.0, 1.0) * 0.045;

    let card = el()
        .key("pull-tension-thumb")
        .absolute(cx - tw * 0.5 + pull_x, cy - th * 0.5 + pull_y)
        .size(tw, th)
        .radius(5.0)
        .continuous_corners()
        .clip_rounded(5.0)
        .scale(lift_scale)
        .rotate(tilt)
        .fill(p.well)
        .border(1.0, Color::WHITE.alpha(0.22 + 0.14 * tension))
        .box_shadow(Shadow::core_animation(
            pull_x * 0.12,
            4.0 + tension * 6.0,
            10.0 + tension * 8.0,
            Color::BLACK.alpha(0.45),
        ))
        .child(el().w_full().h_full().pixels_fit(px, SurfaceFit::Fill));

    Some(
        el().key("pull-tension-layer")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .child(card),
    )
}

/// Subtle physical affine matrix for the notch/pill housing:
/// - On screenshot arrival: smooth Dynamic-Island spring unfurl anchored to Notch / Bottom / Top.
/// - During half-tension pull: gentle magnetic tug (~14% of pull, capped to ~3.5pt).
/// - On pop-off / snap-back: damped harmonic bubble-shake wobble (volume-preserving squash/stretch
///   + tiny counter-recoil opposite the pull direction, zero color splash).
pub(crate) fn notch_bubble_matrix(s: &NotchState) -> [f32; 6] {
    if s.pulling_thumb {
        let [dx, dy] = s.pull_delta;
        let tx = (dx * 0.10).clamp(-3.5, 3.5);
        let ty = (dy * 0.10).clamp(-3.5, 3.5);
        let tension = (dx.hypot(dy) / 34.0).clamp(0.0, 1.0);
        let sx = 1.0 + 0.008 * tension;
        let sy = 1.0 + 0.008 * tension;
        return [sx, 0.0, 0.0, sy, tx, ty];
    }
    if let Some(t) = s.pop_progress {
        let t = t.clamp(0.0, 1.0);
        let decay = (-4.8 * t).exp();
        let wave = (t * 3.5 * std::f32::consts::PI).sin() * decay * s.pop_strength;
        let sx = 1.0 + 0.024 * wave;
        let sy = 1.0 - 0.020 * wave;
        let tx = -s.pop_dir[0] * 4.2 * wave;
        let ty = -s.pop_dir[1] * 4.2 * wave;
        return [sx, 0.0, 0.0, sy, tx, ty];
    }
    [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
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
pub fn notch_dimensions(mode: &NotchMode, density: HudDensity, show_pin: bool) -> (f32, f32) {
    match mode {
        NotchMode::Idle => (156.0, 34.0),
        NotchMode::Hover => (268.0, 38.0),
        NotchMode::Captured => match density {
            HudDensity::Standard => (if show_pin { 516.0 } else { 462.0 }, 78.0),
            HudDensity::Compact => (if show_pin { 282.0 } else { 248.0 }, 40.0),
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
    show_pin: bool,
) -> (f32, f32, f32) {
    let nw = even(geom.width.clamp(160.0, 240.0));
    let nh = even(geom.height.clamp(28.0, 44.0));
    match mode {
        NotchMode::Idle => (nw, nh, 10.0),
        NotchMode::Hover => (even((nw + 148.0).max(340.0)), nh + 46.0, 18.0),
        NotchMode::Captured => match density {
            // Sideways Dynamic Island wings — zero vertical drop below the menu bar!
            HudDensity::Compact => (nw + if show_pin { 290.0 } else { 256.0 }, nh.max(34.0), 12.0),
            // Expanded pop-out tray dropping smoothly below the hardware camera housing.
            HudDensity::Standard => (
                even(if show_pin {
                    (nw + 314.0).max(506.0)
                } else {
                    (nw + 260.0).max(452.0)
                }),
                nh + 78.0,
                20.0,
            ),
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
    let (w, h, r_bot) = notch_popout_dimensions(&s.mode, s.density, s.geom, s.experimental_pin);

    let k_capture = s.keybinds.display(BindSlot::Capture);
    let k_note = s.keybinds.display(BindSlot::HudNote);
    let k_todo = s.keybinds.display(BindSlot::HudTodo);
    let k_ann = s.keybinds.display(BindSlot::HudAnnotate);
    let k_pin = s.keybinds.display(BindSlot::HudPin);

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
                        s.pulling_thumb,
                        s.dragging_thumb,
                        s.arrive_progress,
                        26.0,
                        19.0,
                        p,
                        ty,
                    ))
                    .child(
                        text(if s.dragging_thumb { "Dragging" } else { "Copied" })
                            .font(ty.label)
                            .color(if s.dragging_thumb { p.text_secondary } else { p.text }),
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
                            .on_press(|s: &mut NotchState, tx: &mut Tx| {
                                trigger(tx, TactileCue::Tick);
                                s.enter_note_composer(true);
                            })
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
                            .on_press(|s: &mut NotchState, tx: &mut Tx| {
                                if let Some(id) = s.last_capture_id {
                                    trigger(tx, TactileCue::Check);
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
                            .on_press(|s: &mut NotchState, tx: &mut Tx| {
                                if let Some(id) = s.last_capture_id {
                                    trigger(tx, TactileCue::Tick);
                                    open_annotate_for_id(&s.handles, id);
                                    s.collapse_to_idle();
                                }
                            })
                            .child(text(k_ann.clone()).font(ty.small).color(p.text)),
                        p,
                    ))
                    .children(s.experimental_pin.then(|| {
                        style_tactile_btn(
                            row()
                                .key("cap-c-pin")
                                .hit()
                                .role("button")
                                .label("Pin below notch")
                                .size(22.0, 22.0)
                                .center()
                                .press_scale(0.94)
                                .on_press(|s: &mut NotchState, tx: &mut Tx| {
                                    s.pin_latest_capture(tx);
                                })
                                .child(text(k_pin.clone()).font(ty.small).color(p.text)),
                            p,
                        )
                    }))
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
                                        "Dragging"
                                    } else {
                                        "Copied"
                                    })
                                    .font(ty.label)
                                    .color(if s.dragging_thumb { p.text_secondary } else { p.text }),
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
                            s.pulling_thumb,
                            s.dragging_thumb,
                            s.arrive_progress,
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
                                                .on_press(|s: &mut NotchState, tx: &mut Tx| {
                                                    trigger(tx, TactileCue::Tick);
                                                    s.enter_note_composer(true);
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
                                                .on_press(|s: &mut NotchState, tx: &mut Tx| {
                                                    if let Some(id) = s.last_capture_id {
                                                        trigger(tx, TactileCue::Check);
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
                                                .on_press(|s: &mut NotchState, tx: &mut Tx| {
                                                    if let Some(id) = s.last_capture_id {
                                                        trigger(tx, TactileCue::Tick);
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
                                        ))
                                        .children(s.experimental_pin.then(|| {
                                            style_tactile_btn(
                                                row()
                                                    .key("cap-pin")
                                                    .hit()
                                                    .role("button")
                                                    .h(26.0)
                                                    .px(10.0)
                                                    .gap(5.0)
                                                    .center()
                                                    .press_scale(0.97)
                                                    .on_press(|s: &mut NotchState, tx: &mut Tx| {
                                                        s.pin_latest_capture(tx);
                                                    })
                                                    .child(text("Pin").font(ty.small).color(p.text))
                                                    .child(
                                                        text(k_pin.clone())
                                                            .font(ty.small)
                                                            .color(p.text_muted),
                                                    ),
                                                p,
                                            )
                                        })),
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
                    s.pulling_thumb,
                    s.dragging_thumb,
                    None,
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

    let mut body = el()
        .key("notch-body")
        .hit()
        .size(w, h)
        .corners([0.0, 0.0, r_bot, r_bot])
        .continuous_corners()
        .clip_corners([0.0, 0.0, r_bot, r_bot])
        .fill(Color::BLACK)
        .border_sides(
            [0.0, 1.0, 1.0, 1.0],
            if s.finish == HudFinish::Clean {
                Color::WHITE.alpha(0.08)
            } else {
                finish_bottom_rim(s.finish)
            },
        )
        .motion(SPRING_NOTCH)
        .box_shadow(Shadow::core_animation(0.0, 10.0, 24.0, Color::BLACK.alpha(0.45)))
        .on_pointer_move_local(|s: &mut NotchState, pt, tx| {
            let cur = s.pointer.get();
            s.pointer.set([
                cur[0] + (pt.x - cur[0]) * 0.14,
                cur[1] + (pt.y - cur[1]) * 0.14,
            ]);
            tx.live_only();
        });
    if let Some(mat_bg) = material_layer(
        "notch-material-bg",
        s.finish,
        Some(&s.pointer),
        Some(&s.arrive_pulse),
        w,
        0.95,
        true,
        [0.0, 0.0, r_bot, r_bot],
    ) {
        // Blend smoothly out of true #000000 at the top bezel so the hardware notch
        // and concave ears have zero seam while the brushed metal glows below.
        body = body.child(mat_bg.mask_linear(
            std::f32::consts::PI,
            [(0.0, 0.0), (0.32, 1.0), (1.0, 1.0)],
        ));
    } else if let Some(t) = s.arrive_progress {
        // Clean mode: crisp machined light glint sweeping once along the bottom rim
        let sweep_x = -w * 0.30 + t * (w * 1.6);
        let alpha = (1.0 - t).powi(2) * 0.52;
        if alpha > 0.01 {
            body = body.child(
                el().absolute(sweep_x, h - 2.5)
                    .size(w * 0.42, 2.5)
                    .linear_gradient(
                        std::f32::consts::FRAC_PI_2,
                        [
                            (0.0, Color::WHITE.alpha(0.0)),
                            (0.5, Color::WHITE.alpha(alpha)),
                            (1.0, Color::WHITE.alpha(0.0)),
                        ],
                    ),
            );
        }
    }
    let body = body.child(inner);

    let notch_reveal = Transition::opacity()
        .combined(Transition::scale_anchor(0.76, Vec2::new(0.5, 0.0)))
        .combined(Transition::offset(0.0, -32.0))
        .combined(Transition::blur(5.0))
        .springs(SpringPair::new(Spring::new(0.36, 0.18), Spring::new(0.18, 0.0)));

    let notch_unit = row()
        .key(format!("notch-shell-{}", s.reveal_gen))
        .items_start()
        .transform_matrix(notch_bubble_matrix(s))
        .motion(SPRING_NOTCH)
        .transition(notch_reveal)
        .on_hover_change(|s: &mut NotchState, hovered: bool, _| {
            s.hovered = hovered;
            match s.mode {
                NotchMode::Idle if hovered => s.mode = NotchMode::Hover,
                NotchMode::Hover if !hovered => s.mode = NotchMode::Idle,
                NotchMode::Captured => {
                    if hovered || s.dragging_thumb || s.pulling_thumb {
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
        .accepts_payload(|_: &NotchState, payload: &DragPayload| payload.is::<String>())
        .on_payload_hover(|s: &mut NotchState, hover, tx| s.on_thumb_pull_hover(hover, tx))
        .child(col().w_full().h_full().items_center().child(notch_unit));
    if let Some(pull) = pull_tension_layer(s, p) {
        root = root.child(pull);
    }
    root
}

/// Floating bottom-center matte hardware pill.
fn floating_pill_view(s: &NotchState) -> El {
    let p = if s.finish == HudFinish::Clean {
        s.theme.palette()
    } else {
        ThemePreset::Charcoal.palette()
    };
    let ty = TypeScale::for_font(s.font);
    let (w, h) = notch_dimensions(&s.mode, s.density, s.experimental_pin);
    let k_capture = s.keybinds.display(BindSlot::Capture);
    let k_note = s.keybinds.display(BindSlot::HudNote);
    let k_todo = s.keybinds.display(BindSlot::HudTodo);
    let k_ann = s.keybinds.display(BindSlot::HudAnnotate);
    let k_pin = s.keybinds.display(BindSlot::HudPin);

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
                s.pulling_thumb,
                s.dragging_thumb,
                s.arrive_progress,
                32.0,
                24.0,
                p,
                ty,
            ))
            .child(
                text(if s.dragging_thumb { "Dragging" } else { "Copied" })
                    .font(ty.body_medium)
                    .color(if s.dragging_thumb { p.text_secondary } else { p.text }),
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
                            .on_press(|s: &mut NotchState, tx: &mut Tx| {
                                trigger(tx, TactileCue::Tick);
                                s.enter_note_composer(true);
                            })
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
                            .on_press(|s: &mut NotchState, tx: &mut Tx| {
                                if let Some(id) = s.last_capture_id {
                                    trigger(tx, TactileCue::Check);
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
                            .on_press(|s: &mut NotchState, tx: &mut Tx| {
                                if let Some(id) = s.last_capture_id {
                                    trigger(tx, TactileCue::Tick);
                                    open_annotate_for_id(&s.handles, id);
                                    s.collapse_to_idle();
                                }
                            })
                            .child(text(k_ann.clone()).font(ty.small).color(p.text)),
                        p,
                    ))
                    .children(s.experimental_pin.then(|| {
                        style_tactile_btn(
                            row()
                                .key("cap-c-pin")
                                .hit()
                                .role("button")
                                .label("Pin below notch")
                                .size(24.0, 24.0)
                                .center()
                                .press_scale(0.95)
                                .on_press(|s: &mut NotchState, tx: &mut Tx| {
                                    s.pin_latest_capture(tx);
                                })
                                .child(text(k_pin.clone()).font(ty.small).color(p.text)),
                            p,
                        )
                    })),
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
                    s.pulling_thumb,
                    s.dragging_thumb,
                    s.arrive_progress,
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
                                        .on_press(|s: &mut NotchState, tx: &mut Tx| {
                                            trigger(tx, TactileCue::Tick);
                                            s.enter_note_composer(true);
                                        })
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
                                        .on_press(|s: &mut NotchState, tx: &mut Tx| {
                                            if let Some(id) = s.last_capture_id {
                                                trigger(tx, TactileCue::Check);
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
                                        .on_press(|s: &mut NotchState, tx: &mut Tx| {
                                            if let Some(id) = s.last_capture_id {
                                                trigger(tx, TactileCue::Tick);
                                                open_annotate_for_id(&s.handles, id);
                                                s.collapse_to_idle();
                                            }
                                        })
                                        .child(text("Annotate").font(ty.small).color(p.text))
                                        .child(text(k_ann).font(ty.small).color(p.text_muted)),
                                    p,
                                ))
                                .children(s.experimental_pin.then(|| {
                                    style_tactile_btn(
                                        row()
                                            .key("cap-pin")
                                            .hit()
                                            .role("button")
                                            .h(25.0)
                                            .px(9.0)
                                            .gap(5.0)
                                            .center()
                                            .press_scale(0.97)
                                            .on_press(|s: &mut NotchState, tx: &mut Tx| {
                                                s.pin_latest_capture(tx);
                                            })
                                            .child(text("Pin").font(ty.small).color(p.text))
                                            .child(text(k_pin).font(ty.small).color(p.text_muted)),
                                        p,
                                    )
                                })),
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
                    s.pulling_thumb,
                    s.dragging_thumb,
                    None,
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

    let mut chassis = el()
        .key("notch-chassis")
        .w_full()
        .h_full()
        .radius(R_FRAME)
        .continuous_corners()
        .clip_rounded(R_FRAME)
        .fill(p.panel_translucent)
        .gradient(p.panel_top.alpha(0.96), p.panel_bot.alpha(0.96))
        .border_gradient(
            1.0,
            if s.finish == HudFinish::Clean {
                p.border_top
            } else {
                Color::WHITE.alpha(0.20)
            },
            if s.finish == HudFinish::Clean {
                p.border_bot
            } else {
                finish_bottom_rim(s.finish)
            },
        )
        .box_shadow(inset_top_light(p))
        .motion(SPRING_NOTCH)
        .on_pointer_move_local(|s: &mut NotchState, pt, tx| {
            let cur = s.pointer.get();
            s.pointer.set([
                cur[0] + (pt.x - cur[0]) * 0.14,
                cur[1] + (pt.y - cur[1]) * 0.14,
            ]);
            tx.live_only();
        });
    if let Some(mat_bg) = material_layer(
        "hud-pill-material-bg",
        s.finish,
        Some(&s.pointer),
        Some(&s.arrive_pulse),
        w,
        0.95,
        true,
        [R_FRAME; 4],
    ) {
        chassis = chassis.child(mat_bg);
    } else if let Some(t) = s.arrive_progress {
        // Clean mode: crisp machined hairline sheen gliding across the top bevel
        let sweep_x = -w * 0.30 + t * (w * 1.6);
        let alpha = (1.0 - t).powi(2) * 0.55;
        if alpha > 0.01 {
            chassis = chassis.child(
                el().absolute(sweep_x, 0.0)
                    .size(w * 0.44, 2.0)
                    .linear_gradient(
                        std::f32::consts::FRAC_PI_2,
                        [
                            (0.0, Color::WHITE.alpha(0.0)),
                            (0.5, Color::WHITE.alpha(alpha)),
                            (1.0, Color::WHITE.alpha(0.0)),
                        ],
                    ),
            );
        }
    }
    let chassis = chassis.child(inner);

    let pill_reveal = Transition::opacity()
        .combined(Transition::scale(0.84))
        .combined(Transition::offset(
            0.0,
            if s.position == HudPosition::Top { -24.0 } else { 28.0 },
        ))
        .combined(Transition::blur(5.0))
        .springs(SpringPair::new(Spring::new(0.34, 0.18), Spring::new(0.18, 0.0)));

    let shell = el()
        .key(format!("notch-shell-{}", s.reveal_gen))
        .hit()
        .size(w, h)
        .radius(R_FRAME)
        .continuous_corners()
        .transform_matrix(notch_bubble_matrix(s))
        .motion(SPRING_NOTCH)
        .transition(pill_reveal)
        .box_shadow(chassis_shadow_contact(p))
        .box_shadow(chassis_shadow_ambient(p))
        .system_material(SystemMaterial::Popover)
        .on_hover_change(|s: &mut NotchState, hovered: bool, _| {
            s.hovered = hovered;
            match s.mode {
                NotchMode::Idle if hovered => s.mode = NotchMode::Hover,
                NotchMode::Hover if !hovered => s.mode = NotchMode::Idle,
                NotchMode::Captured => {
                    if hovered || s.dragging_thumb || s.pulling_thumb {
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
    let mut root = el()
        .key("notch-canvas")
        .w_full()
        .h_full()
        .accepts_payload(|_: &NotchState, payload: &DragPayload| payload.is::<String>())
        .on_payload_hover(|s: &mut NotchState, hover, tx| s.on_thumb_pull_hover(hover, tx))
        .child(placed);
    if let Some(pull) = pull_tension_layer(s, p) {
        root = root.child(pull);
    }
    root
}

pub fn notch_view(s: &NotchState, _cx: &mut Cx<NotchState>) -> El {
    // Keep the overlay empty while hidden (`Idle`) so `OverlaySpec::animate_reveal()`
    // sees `notch-shell-*` mount from absent -> present and plays its full spring+blur entrance.
    if matches!(s.mode, NotchMode::Idle) {
        return el().key("notch-canvas").w_full().h_full();
    }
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
