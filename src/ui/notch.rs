//! Boxy Machined Notch HUD with 120Hz Rune spring animations.
//!
//! Styled after Raptor 3 matte graphite & Streamline Moderne stainless steel:
//! sharp 6px architectural corners, 1px steel bezels, subtle 2px vermilion signal trim,
//! monospace stencil telemetry, and crisp vertical seam dividers.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rune::{
    Color, Cx, El, Key, KeyEvent, Pixels, SurfaceFit, SystemMaterial, TextEdit, Transition, Tx, col,
    el, row, spacer, text, text_input,
};

use crate::store::HudPosition;
use crate::ui::SharedHandles;
use crate::ui::theme::{
    Palette, R_CARD, R_CTRL, R_FRAME, SPRING_NOTCH, SPRING_SNAPPY, ThemePreset,
    chassis_shadow_ambient, chassis_shadow_contact, font_body, font_mono_brand, font_mono_label,
    font_mono_micro, h_seam, keycap, status_led, v_seam,
};

pub const NOTCH_CANVAS: (f32, f32) = (560.0, 220.0);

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

pub struct NotchState {
    pub theme: ThemePreset,
    pub position: HudPosition,
    pub mode: NotchMode,
    pub hovered: bool,
    pub open_todos: usize,
    pub last_capture_id: Option<u64>,
    pub last_capture_dims: (u32, u32),
    pub last_capture_app: Option<String>,
    pub last_thumb: Option<Pixels>,
    pub note_input: TextEdit,
    pub hide_gen: u64,
    pub handles: Arc<OnceLock<SharedHandles>>,
}

impl NotchState {
    pub fn new(
        open_todos: usize,
        theme: ThemePreset,
        position: HudPosition,
        handles: Arc<OnceLock<SharedHandles>>,
    ) -> Self {
        Self {
            theme,
            position,
            mode: NotchMode::Idle,
            hovered: false,
            open_todos,
            last_capture_id: None,
            last_capture_dims: (0, 0),
            last_capture_app: None,
            last_thumb: None,
            note_input: TextEdit::new(""),
            hide_gen: 0,
            handles,
        }
    }

    pub fn schedule_auto_hide(&mut self, secs: f64) {
        self.hide_gen = self.hide_gen.wrapping_add(1);
        let token = self.hide_gen;
        let handles = self.handles.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs_f64(secs));
            if let Some(h) = handles.get() {
                h.notch.update(move |n, _| {
                    if n.hide_gen == token && !(n.hovered && matches!(n.mode, NotchMode::Captured)) {
                        n.collapse_to_idle();
                    }
                });
            }
        });
    }

    pub fn enter_note_composer(&mut self, attach_last_capture: bool) {
        if !attach_last_capture {
            self.last_capture_id = None;
            self.last_thumb = None;
            self.last_capture_dims = (0, 0);
        }
        self.note_input = TextEdit::new("");
        self.note_input.focused = true;
        self.mode = NotchMode::NoteComposer;
        self.hide_gen = self.hide_gen.wrapping_add(1);
        if let Some(h) = self.handles.get() {
            h.notch.request_keys();
        }
    }

    pub fn collapse_to_idle(&mut self) {
        self.note_input.focused = false;
        self.mode = NotchMode::Idle;
        self.hide_gen = self.hide_gen.wrapping_add(1);
        if let Some(h) = self.handles.get() {
            h.notch.release_keys();
            h.notch.fade_out(Duration::from_millis(160));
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

pub fn notch_poll(_s: &mut NotchState, _now: f64, _tx: &mut Tx) -> bool {
    false
}

pub fn notch_on_key(s: &mut NotchState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match s.mode {
        NotchMode::Captured => match &ev.key {
            Key::Text(t) if t.eq_ignore_ascii_case("n") => {
                s.enter_note_composer(true);
                true
            }
            Key::Text(t) if t.eq_ignore_ascii_case("a") => {
                if let Some(id) = s.last_capture_id {
                    crate::ui::open_annotate_for_id(&s.handles, id);
                    s.collapse_to_idle();
                }
                true
            }
            Key::Text(t) if t.eq_ignore_ascii_case("t") => {
                if let Some(id) = s.last_capture_id {
                    s.open_todos = crate::ui::promote_capture_to_todo(&s.handles, id);
                    s.show_toast("Added capture to To-Do list", false, 2.0);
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
    let open_count = crate::ui::save_note_from_notch(&s.handles, attach_id, blurb);
    s.open_todos = open_count;
    s.note_input.clear();
    let msg = if attach_id.is_some() {
        "Note attached & added to To-Dos"
    } else {
        "Saved to To-Do inbox"
    };
    s.show_toast(msg, false, 2.4);
}

fn hover_segment(
    key: &'static str,
    label: &'static str,
    shortcut: &'static str,
    led: Option<Color>,
    p: Palette,
    on_click: impl Fn(&mut NotchState, &mut Tx) + 'static,
) -> El {
    let mut seg = row()
        .key(key)
        .hit()
        .role("button")
        .label(label)
        .grow(1.0)
        .h_full()
        .px(10.0)
        .gap(6.0)
        .center()
        .radius(R_CTRL)
        .hover(p.surface_hover)
        .press_scale(0.97)
        .motion(SPRING_SNAPPY)
        .on_press(on_click);
    if let Some(c) = led {
        seg = seg.child(status_led(c, 5.0));
    }
    seg.child(text(label).font(font_mono_label()).color(p.text))
        .child(keycap(shortcut, p))
}

fn thumb_frame(thumb: Option<&Pixels>, w: f32, h: f32, p: Palette) -> El {
    let box_el = el()
        .key("notch-thumb")
        .size(w, h)
        .radius(R_CARD)
        .clip_rounded(R_CARD)
        .fill(p.well)
        .border(1.0, p.border_strong);
    if let Some(px) = thumb {
        box_el.child(el().w_full().h_full().pixels_fit(px, SurfaceFit::Fill))
    } else {
        box_el
            .center()
            .child(text("RAW").font(font_mono_micro()).color(p.text_muted))
    }
}

pub fn notch_dimensions(mode: &NotchMode, open_todos: usize) -> (f32, f32) {
    match mode {
        NotchMode::Idle => (if open_todos > 0 { 222.0 } else { 184.0 }, 30.0),
        NotchMode::Hover => (368.0, 38.0),
        NotchMode::Captured => (524.0, 82.0),
        NotchMode::NoteComposer => (492.0, 148.0),
        NotchMode::Toast { .. } => (388.0, 38.0),
    }
}

pub fn notch_view(s: &NotchState, _cx: &mut Cx<NotchState>) -> El {
    let p = s.theme.palette();
    let (w, h) = notch_dimensions(&s.mode, s.open_todos);

    let swap = Transition::opacity()
        .combined(Transition::scale(0.97))
        .combined(Transition::offset(0.0, -3.0));

    let show_trim = matches!(
        s.mode,
        NotchMode::Captured | NotchMode::NoteComposer | NotchMode::Toast { .. }
    );

    let inner: El = match &s.mode {
        NotchMode::Idle => {
            let mut r = row()
                .key("mode-idle")
                .w_full()
                .h_full()
                .px(10.0)
                .gap(8.0)
                .center_y()
                .transition(swap)
                .child(status_led(p.signal, 6.0))
                .child(text("SNAPNOTE").font(font_mono_brand()).color(p.text))
                .child(spacer())
                .child(keycap("⌥⇧S", p));
            if s.open_todos > 0 {
                r = r.child(v_seam(p, 14.0)).child(
                    text(format!("{:02}", s.open_todos))
                        .font(font_mono_label())
                        .color(p.text_secondary),
                );
            }
            r
        }
        NotchMode::Hover => row()
            .key("mode-hover")
            .w_full()
            .h_full()
            .padding(3.0)
            .gap(3.0)
            .center_y()
            .transition(swap)
            .child(hover_segment(
                "btn-snap",
                "SNAP",
                "⌥⇧S",
                Some(p.signal),
                p,
                |s, _| crate::ui::trigger_screen_capture(&s.handles),
            ))
            .child(v_seam(p, 18.0))
            .child(hover_segment("btn-note", "NOTE", "⌥⇧N", None, p, |s, _| {
                s.enter_note_composer(false);
            }))
            .child(v_seam(p, 18.0))
            .child(hover_segment("btn-inbox", "INBOX", "⌥⇧T", None, p, |s, _| {
                crate::ui::open_inbox(&s.handles);
            })),
        NotchMode::Captured => {
            let dims = if s.last_capture_dims.0 > 0 {
                format!("{}×{}", s.last_capture_dims.0, s.last_capture_dims.1)
            } else {
                "PNG".into()
            };
            let sub = match &s.last_capture_app {
                Some(app) if !app.is_empty() => format!("{dims} PX  //  {app}"),
                _ => format!("{dims} PX  //  READY TO PASTE"),
            };
            row()
                .key("mode-captured")
                .w_full()
                .h_full()
                .px(12.0)
                .gap(12.0)
                .center_y()
                .transition(swap)
                .child(thumb_frame(s.last_thumb.as_ref(), 70.0, 54.0, p))
                .child(
                    col()
                        .grow(1.0)
                        .h_fit()
                        .justify_center()
                        .gap(4.0)
                        .child(
                            row()
                                .gap(7.0)
                                .center_y()
                                .child(status_led(p.sage, 6.0))
                                .child(
                                    text("COPIED TO CLIPBOARD")
                                        .font(font_mono_brand())
                                        .color(p.text),
                                ),
                        )
                        .child(text(sub).font(font_mono_micro()).color(p.text_muted))
                        .child(
                            row()
                                .gap(6.0)
                                .center_y()
                                .child(
                                    row()
                                        .key("cap-add-note")
                                        .hit()
                                        .role("button")
                                        .h(23.0)
                                        .px(8.0)
                                        .gap(6.0)
                                        .center_y()
                                        .radius(R_CTRL)
                                        .fill(p.signal.alpha(0.16))
                                        .hover(p.signal.alpha(0.25))
                                        .border(1.0, p.signal.alpha(0.65))
                                        .press_scale(0.96)
                                        .on_press(|s: &mut NotchState| s.enter_note_composer(true))
                                        .child(keycap("N", p))
                                        .child(
                                            text("ADD NOTE")
                                                .font(font_mono_micro())
                                                .color(p.signal),
                                        ),
                                )
                                .child(
                                    row()
                                        .key("cap-todo")
                                        .hit()
                                        .role("button")
                                        .h(23.0)
                                        .px(8.0)
                                        .gap(6.0)
                                        .center_y()
                                        .radius(R_CTRL)
                                        .fill(p.surface)
                                        .hover(p.surface_hover)
                                        .border(1.0, p.border_strong)
                                        .press_scale(0.96)
                                        .on_press(|s: &mut NotchState| {
                                            if let Some(id) = s.last_capture_id {
                                                s.open_todos = crate::ui::promote_capture_to_todo(&s.handles, id);
                                                s.show_toast("Added capture to To-Do list", false, 2.0);
                                            }
                                        })
                                        .child(keycap("T", p))
                                        .child(
                                            text("TO-DO")
                                                .font(font_mono_micro())
                                                .color(p.text),
                                        ),
                                )
                                .child(
                                    row()
                                        .key("cap-annotate")
                                        .hit()
                                        .role("button")
                                        .h(23.0)
                                        .px(8.0)
                                        .gap(6.0)
                                        .center_y()
                                        .radius(R_CTRL)
                                        .fill(p.surface)
                                        .hover(p.surface_hover)
                                        .border(1.0, p.border_strong)
                                        .press_scale(0.96)
                                        .on_press(|s: &mut NotchState| {
                                            if let Some(id) = s.last_capture_id {
                                                crate::ui::open_annotate_for_id(&s.handles, id);
                                                s.collapse_to_idle();
                                            }
                                        })
                                        .child(keycap("A", p))
                                        .child(
                                            text("ANNOTATE")
                                                .font(font_mono_micro())
                                                .color(p.text),
                                        ),
                                )
                                .child(spacer())
                                .child(
                                    row()
                                        .key("cap-dismiss")
                                        .hit()
                                        .role("button")
                                        .h(23.0)
                                        .px(6.0)
                                        .center()
                                        .radius(R_CTRL)
                                        .hover(p.surface_hover)
                                        .on_press(|s: &mut NotchState| s.collapse_to_idle())
                                        .child(
                                            text("ESC")
                                                .font(font_mono_micro())
                                                .color(p.text_muted),
                                        ),
                                ),
                        ),
                )
        }
        NotchMode::NoteComposer => {
            let has_snap = s.last_capture_id.is_some();
            let title_label = if has_snap {
                "ATTACH NOTE // CAPTURE"
            } else {
                "QUICK BLURB // TO-DO"
            };
            let placeholder = if has_snap {
                "Add context for this capture (#rail #hr #exec)..."
            } else {
                "Jot a quick blurb or to-do (#tags supported)..."
            };
            let input_field = text_input(&s.note_input, font_body())
                .key("notch-note-input")
                .label("Note blurb")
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

            let mut top_row = row().w_full().px(14.0).pt(12.0).gap(12.0).center_y();
            if has_snap {
                top_row = top_row.child(thumb_frame(s.last_thumb.as_ref(), 68.0, 50.0, p));
            }
            top_row = top_row.child(
                col()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .h_fit()
                    .justify_center()
                    .gap(6.0)
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(6.0)
                            .child(status_led(p.signal, 6.0))
                            .child(text(title_label).font(font_mono_label()).color(p.text))
                            .child(spacer())
                            .child(text("LOCAL + MCP").font(font_mono_micro()).color(p.text_muted)),
                    )
                    .child(
                        row()
                            .key("note-input-box")
                            .hit()
                            .w_full()
                            .h(34.0)
                            .px(10.0)
                            .center_y()
                            .radius(R_CARD)
                            .fill(p.well)
                            .border(1.0, p.signal.alpha(0.70))
                            .child(input_field),
                    ),
            );

            let footer = row()
                .w_full()
                .px(14.0)
                .py(9.0)
                .center_y()
                .gap(8.0)
                .child(
                    text("#RAIL  #HR  #EXEC  AUTO-TAG")
                        .font(font_mono_micro())
                        .color(p.text_muted),
                )
                .child(spacer())
                .child(
                    row()
                        .key("note-cancel")
                        .hit()
                        .role("button")
                        .h(25.0)
                        .px(9.0)
                        .center()
                        .radius(R_CTRL)
                        .fill(p.surface)
                        .hover(p.surface_hover)
                        .border(1.0, p.border)
                        .on_press(|s: &mut NotchState| s.collapse_to_idle())
                        .child(text("CANCEL").font(font_mono_micro()).color(p.text_secondary)),
                )
                .child(
                    row()
                        .key("note-save")
                        .hit()
                        .role("button")
                        .h(25.0)
                        .px(10.0)
                        .gap(6.0)
                        .center()
                        .radius(R_CTRL)
                        .fill(p.signal)
                        .hover(p.signal.alpha(0.88))
                        .press_scale(0.96)
                        .on_press(submit_notch_note)
                        .child(text("SAVE").font(font_mono_label()).color(Color::WHITE))
                        .child(
                            text("↩")
                                .font(font_mono_micro())
                                .color(Color::WHITE.alpha(0.85)),
                        ),
                );

            col()
                .key("mode-note")
                .w_full()
                .h_full()
                .justify_between()
                .transition(swap)
                .child(top_row)
                .child(col().w_full().child(h_seam(p)).child(footer))
        }
        NotchMode::Toast { message, is_agent } => {
            let accent = if *is_agent { p.signal } else { p.sage };
            let badge_text = if *is_agent { "AGENT" } else { "SAVED" };
            row()
                .key("mode-toast")
                .w_full()
                .h_full()
                .px(12.0)
                .gap(9.0)
                .center_y()
                .transition(swap)
                .child(status_led(accent, 6.0))
                .child(
                    row()
                        .h(18.0)
                        .px(6.0)
                        .center()
                        .radius(R_CTRL)
                        .fill(accent)
                        .child(text(badge_text).font(font_mono_micro()).color(Color::WHITE)),
                )
                .child(
                    text(message.clone())
                        .font(font_body())
                        .color(p.text)
                        .truncate()
                        .grow(1.0),
                )
        }
    };

    let mut frame_inner = row().w_full().h_full();
    if show_trim {
        frame_inner = frame_inner.child(el().w(3.0).h_full().fill(p.signal));
    }
    frame_inner = frame_inner.child(el().grow(1.0).h_full().child(inner));

    let chassis = el()
        .key("notch-chassis")
        .w_full()
        .h_full()
        .radius(R_FRAME)
        .clip_rounded(R_FRAME)
        .fill(p.panel_translucent)
        .border(1.0, p.border_strong)
        .motion(SPRING_NOTCH)
        .child(frame_inner);

    let shell = el()
        .key("notch-shell")
        .hit()
        .size(w, h)
        .radius(R_FRAME)
        .motion(SPRING_NOTCH)
        .box_shadow(chassis_shadow_contact(p))
        .box_shadow(chassis_shadow_ambient(p))
        .system_material(SystemMaterial::Popover)
        .on_hover_change(|s: &mut NotchState, hovered: bool, _| {
            s.hovered = hovered;
            match s.mode {
                NotchMode::Idle if hovered => s.mode = NotchMode::Hover,
                NotchMode::Hover if !hovered => s.mode = NotchMode::Idle,
                _ => {}
            }
        })
        .child(chassis);

    let canvas = col().key("notch-canvas").w_full().h_full().items_center();
    match s.position {
        HudPosition::Bottom => canvas.justify_end().pb(16.0).child(shell),
        HudPosition::TopNotch => canvas.pt(8.0).child(shell),
    }
}

/// Headless `--snap` scene wrapper matching the active theme palette and HUD anchor.
pub fn notch_scene_backdrop(notch: El, label: &str, theme: ThemePreset, position: HudPosition) -> El {
    let p = theme.palette();
    match position {
        HudPosition::Bottom => col()
            .w_full()
            .h_full()
            .fill(p.bg)
            .child(
                row()
                    .w_full()
                    .justify_center()
                    .pt(16.0)
                    .child(text(label).font(font_mono_micro()).color(p.text_muted)),
            )
            .child(notch),
        HudPosition::TopNotch => col()
            .w_full()
            .h_full()
            .fill(p.bg)
            .child(notch)
            .child(
                row()
                    .w_full()
                    .justify_center()
                    .pb(14.0)
                    .child(text(label).font(font_mono_micro()).color(p.text_muted)),
            ),
    }
}
