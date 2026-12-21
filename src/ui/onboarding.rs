//! Minimalist 4-step First-Run Setup Wizard & Interactive Drag-Out Demo for Blurb.
//!
//! Guides new users cleanly through:
//!   0. Welcome & macOS Screen Recording permission shortcut
//!   1. HUD placement (Bottom / Top / Notch), density & theme (with live HUD preview)
//!   2. Live-adjustable global shortcuts & post-capture HUD keys
//!   3. Interactive hands-on Pull & Drop demo right inside the wizard

use std::path::PathBuf;
use std::time::{Duration, Instant};

use rune::{
    Color, Cursor, DragPayload, El, PayloadDragOutcome, PayloadHover, Pixels, Shadow, SurfaceFit,
    Transition, Tx, col, el, row, spacer, text,
};

use crate::imaging::RgbaBuffer;

use crate::model::{BindSlot, HudDensity, HudPosition};
use crate::platform::open_screen_recording_settings;
use crate::ui::actions::{
    InboxState, demo_preview_thumb, preview_hud, reset_keybinds, set_hud_density, set_theme,
    trigger_screen_capture,
};
use crate::ui::icons::{
    icon_arrow_left, icon_camera, icon_check, icon_pencil, icon_play, icon_plus, icon_reset,
};
use crate::ui::notch::notch_ear;
use crate::ui::settings::{bind_row, position_preview_card};
use crate::ui::theme::{
    APP_VERSION, Palette, R_CARD, R_CTRL, SPRING_SNAPPY, ThemePreset, TypeScale, banner_bar,
    grain_overlay, h_seam, header_divider, keycap, seg_button, seg_group, style_card,
    style_primary_btn, style_tactile_btn,
};

pub const WIZARD_STEP_LABELS: [&str; 4] = ["Welcome", "Placement", "Shortcuts", "Try It"];

/// Interactive state for Step 4's live hands-on Notch Pull & Drop playground.
#[derive(Clone, Default)]
pub struct WizardDemoState {
    pub pulling: bool,
    pub dropped: bool,
    pub dropped_thumb: Option<Pixels>,
    pub dropped_name: Option<String>,
    pub drop_hovered: bool,
    pub shake_progress: Option<f32>,
    pub shake_gen: u64,
}

impl WizardDemoState {
    pub fn reset(&mut self) {
        self.pulling = false;
        self.dropped = false;
        self.dropped_thumb = None;
        self.dropped_name = None;
        self.drop_hovered = false;
        self.shake_progress = None;
    }
}

/// Triggers a subtle 340ms damped bubble-shake wobble on the wizard's miniature notch.
pub fn trigger_wizard_notch_shake(s: &mut InboxState) {
    s.wizard_demo.shake_gen = s.wizard_demo.shake_gen.wrapping_add(1);
    let burst_gen = s.wizard_demo.shake_gen;
    s.wizard_demo.shake_progress = Some(0.0);
    let handles = s.handles.clone();
    std::thread::spawn(move || {
        const DURATION_SECS: f32 = 0.34;
        let start = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(16));
            let t = (start.elapsed().as_secs_f32() / DURATION_SECS).min(1.0);
            let Some(h) = handles.get() else { break };
            let done = t >= 1.0;
            h.inbox.update(move |st, _| {
                if st.wizard_demo.shake_gen == burst_gen {
                    st.wizard_demo.shake_progress = if done { None } else { Some(t) };
                }
            });
            if done {
                break;
            }
        }
    });
}

fn demo_notch_matrix(shake: Option<f32>, pulling: bool) -> [f32; 6] {
    if pulling {
        return [1.008, 0.0, 0.0, 1.008, 0.0, 2.0];
    }
    if let Some(t) = shake {
        let t = t.clamp(0.0, 1.0);
        let wave = (t * 3.5 * std::f32::consts::PI).sin() * (-4.8 * t).exp();
        return [1.0 + 0.024 * wave, 0.0, 0.0, 1.0 - 0.020 * wave, 0.0, -3.5 * wave];
    }
    [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
}

/// Minimalist GPU-rendered Option A ("Drop Blurb") emblem matching Blurb's macOS App Icon.
fn drop_blurb_emblem(p: Palette) -> El {
    el().key("wizard-emblem")
        .size(64.0, 64.0)
        .radius(15.0)
        .continuous_corners()
        .clip_rounded(15.0)
        .fill(Color::srgb(0x161618))
        .gradient(Color::srgb(0x28282C), Color::srgb(0x141416))
        .border(1.0, Color::WHITE.alpha(0.14))
        .box_shadow(Shadow::core_animation(0.0, 6.0, 16.0, Color::BLACK.alpha(0.35)))
        // Pitch-black top hardware notch
        .child(
            col().w_full().items_center().child(
                el().w(26.0)
                    .h(6.0)
                    .corners([0.0, 0.0, 3.0, 3.0])
                    .fill(Color::BLACK),
            ),
        )
        // Subtle matte-terracotta drop tick
        .child(
            el().absolute(27.0, 10.0)
                .size(10.0, 2.0)
                .radius(1.0)
                .fill(p.primary_top.alpha(0.80)),
        )
        // Sculpted warm-bone chat blurb dropping cleanly in center
        .child(
            col()
                .absolute(13.0, 17.0)
                .size(38.0, 28.0)
                .px(6.0)
                .py(6.0)
                .gap(4.5)
                .justify_center()
                .radius(8.0)
                .continuous_corners()
                .fill(Color::srgb(0xF2EFEA))
                .box_shadow(Shadow::core_animation(0.0, 3.0, 8.0, Color::BLACK.alpha(0.40)))
                .child(
                    row()
                        .w_full()
                        .gap(4.0)
                        .center_y()
                        .child(el().size(11.0, 4.5).radius(2.25).fill(p.primary_top))
                        .child(el().grow(1.0).h(3.5).radius(1.75).fill(Color::srgb(0x2B2B30))),
                )
                .child(
                    el().w(20.0)
                        .h(3.5)
                        .radius(1.75)
                        .fill(Color::srgb(0x2B2B30).alpha(0.32)),
                ),
        )
        // Subtle speech tail cue
        .child(
            el().absolute(20.0, 43.0)
                .size(7.0, 7.0)
                .rotate(0.78)
                .radius(1.5)
                .fill(Color::srgb(0xEAE6E0)),
        )
}

fn capability_card(
    key: &'static str,
    icon: El,
    title: &'static str,
    body: &'static str,
    p: Palette,
    ty: TypeScale,
) -> El {
    style_card(
        col()
            .key(key)
            .w_full()
            .padding(14.0)
            .gap(8.0)
            .child(
                row()
                    .size(28.0, 28.0)
                    .center()
                    .radius(7.0)
                    .continuous_corners()
                    .fill(p.well)
                    .border(1.0, p.border)
                    .child(icon),
            )
            .child(text(title).font(ty.body_medium).color(p.text))
            .child(
                text(body)
                    .font(ty.meta)
                    .color(p.text_muted)
                    .wrap()
                    .w_full(),
            ),
        p,
    )
    .grow(1.0)
    .shrink()
    .min_w(0.0)
}

fn step_welcome(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let title_fg = if s.theme == ThemePreset::MatteClay {
        p.header_text
    } else {
        p.text
    };
    let sub_fg = if s.theme == ThemePreset::MatteClay {
        p.header_muted
    } else {
        p.text_secondary
    };
    let k_cap = s.store.keybinds.display(BindSlot::Capture);

    let hero = col()
        .w_full()
        .items_center()
        .gap(10.0)
        .child(drop_blurb_emblem(p))
        .child(
            text("Welcome to Blurb")
                .font(ty.title)
                .color(title_fg),
        )
        .child(
            text("Capture regions, pull them straight from your notch, and jot quick blurbs.")
                .font(ty.body)
                .color(sub_fg),
        );

    let cards = row()
        .w_full()
        .gap(10.0)
        .child(capability_card(
            "cap-snap",
            icon_camera(14.0, p.primary_top),
            "Instant capture",
            "Snap any region straight to your clipboard without breaking flow.",
            p,
            ty,
        ))
        .child(capability_card(
            "cap-drag",
            icon_play(12.0, p.primary_top),
            "Pull & drop",
            "Grab the thumbnail out of the notch and drop it into Slack, Mail, or decks.",
            p,
            ty,
        ))
        .child(capability_card(
            "cap-todo",
            icon_pencil(13.0, p.primary_top),
            "Opt-in blurbs",
            "Press N to attach a quick to-do, or A to redact sensitive details.",
            p,
            ty,
        ));

    let perm_card = style_card(
        row()
            .w_full()
            .px(15.0)
            .py(11.0)
            .gap(14.0)
            .center_y()
            .child(
                col()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .gap(2.0)
                    .child(text("macOS Screen Recording").font(ty.body_medium).color(p.text))
                    .child(
                        text(format!(
                            "macOS prompts once on your first {k_cap} capture — or enable it now in Privacy Settings."
                        ))
                        .font(ty.meta)
                        .color(p.text_muted)
                        .wrap()
                        .w_full(),
                    ),
            )
            .child(style_tactile_btn(
                row()
                    .key("wizard-open-privacy")
                    .role("button")
                    .h(28.0)
                    .px(11.0)
                    .center()
                    .press_scale(0.97)
                    .on_press(|s: &mut InboxState| {
                        open_screen_recording_settings();
                        s.banner = Some("Opened Screen Recording settings".into());
                    })
                    .child(text("Open Settings ↗").font(ty.small).color(p.text)),
                p,
            )),
        p,
    );

    col()
        .key("wizard-step-0")
        .w_full()
        .gap(18.0)
        .items_center()
        .child(hero)
        .child(cards)
        .child(perm_card)
}

fn step_placement(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let title_fg = if s.theme == ThemePreset::MatteClay {
        p.header_text
    } else {
        p.text
    };
    let sub_fg = if s.theme == ThemePreset::MatteClay {
        p.header_muted
    } else {
        p.text_secondary
    };

    let preview_btn = style_tactile_btn(
        row()
            .key("wizard-preview-hud")
            .role("button")
            .h(27.0)
            .px(11.0)
            .gap(6.0)
            .center()
            .press_scale(0.97)
            .on_press(|s: &mut InboxState| preview_hud(s))
            .child(icon_play(10.0, p.accent))
            .child(text("Preview Live").font(ty.small).color(p.text)),
        p,
    );

    let positions_row = row()
        .w_full()
        .gap(10.0)
        .child(position_preview_card(
            "wiz-pos-bottom",
            HudPosition::Bottom,
            s.hud_position == HudPosition::Bottom,
            p,
            ty,
        ))
        .child(position_preview_card(
            "wiz-pos-top",
            HudPosition::Top,
            s.hud_position == HudPosition::Top,
            p,
            ty,
        ))
        .child(position_preview_card(
            "wiz-pos-notch",
            HudPosition::Notch,
            s.hud_position == HudPosition::Notch,
            p,
            ty,
        ));

    let density_picker = seg_group(
        row()
            .gap(2.0)
            .child(seg_button(
                "wiz-den-standard",
                "Standard",
                s.store.hud_density == HudDensity::Standard,
                10.0,
                p,
                ty,
                |st: &mut InboxState| set_hud_density(st, HudDensity::Standard),
            ))
            .child(seg_button(
                "wiz-den-compact",
                "Compact",
                s.store.hud_density == HudDensity::Compact,
                10.0,
                p,
                ty,
                |st: &mut InboxState| set_hud_density(st, HudDensity::Compact),
            )),
        p,
    );

    let theme_picker = seg_group(
        row()
            .gap(2.0)
            .child(seg_button(
                "wiz-theme-charcoal",
                "Charcoal",
                s.theme == ThemePreset::Charcoal,
                10.0,
                p,
                ty,
                |st: &mut InboxState| set_theme(st, ThemePreset::Charcoal),
            ))
            .child(seg_button(
                "wiz-theme-stone",
                "Stone",
                s.theme == ThemePreset::Stone,
                10.0,
                p,
                ty,
                |st: &mut InboxState| set_theme(st, ThemePreset::Stone),
            ))
            .child(seg_button(
                "wiz-theme-clay",
                "Clay",
                s.theme == ThemePreset::MatteClay,
                10.0,
                p,
                ty,
                |st: &mut InboxState| set_theme(st, ThemePreset::MatteClay),
            )),
        p,
    );

    let tune_card = style_card(
        col()
            .w_full()
            .child(
                row()
                    .w_full()
                    .px(15.0)
                    .py(11.0)
                    .gap(14.0)
                    .center_y()
                    .child(
                        col()
                            .grow(1.0)
                            .gap(2.0)
                            .child(text("Post-capture style").font(ty.body_medium).color(p.text))
                            .child(
                                text("Full drop-down tray or single-line compact wings")
                                    .font(ty.meta)
                                    .color(p.text_muted),
                            ),
                    )
                    .child(density_picker),
            )
            .child(h_seam(p))
            .child(
                row()
                    .w_full()
                    .px(15.0)
                    .py(11.0)
                    .gap(14.0)
                    .center_y()
                    .child(
                        col()
                            .grow(1.0)
                            .gap(2.0)
                            .child(text("Surface theme").font(ty.body_medium).color(p.text))
                            .child(
                                text("Bead-blasted matte finish for Inbox and floating HUD")
                                    .font(ty.meta)
                                    .color(p.text_muted),
                            ),
                    )
                    .child(theme_picker),
            ),
        p,
    );

    col()
        .key("wizard-step-1")
        .w_full()
        .gap(16.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    col()
                        .gap(3.0)
                        .child(text("Where should Blurb live?").font(ty.title).color(title_fg))
                        .child(
                            text("Click any option to see it pop up live on your screen.")
                                .font(ty.meta)
                                .color(sub_fg),
                        ),
                )
                .child(preview_btn),
        )
        .child(positions_row)
        .child(tune_card)
}

fn step_shortcuts(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let title_fg = if s.theme == ThemePreset::MatteClay {
        p.header_text
    } else {
        p.text
    };
    let sub_fg = if s.theme == ThemePreset::MatteClay {
        p.header_muted
    } else {
        p.text_secondary
    };

    let reset_btn = style_tactile_btn(
        row()
            .key("wizard-reset-binds")
            .role("button")
            .h(27.0)
            .px(10.0)
            .gap(6.0)
            .center()
            .press_scale(0.97)
            .on_press(|st: &mut InboxState| reset_keybinds(st))
            .child(icon_reset(12.0, p.text_secondary))
            .child(text("Reset").font(ty.small).color(p.text)),
        p,
    );

    let mut global_card = col().w_full();
    for (idx, slot) in BindSlot::GLOBAL.iter().enumerate() {
        if idx > 0 {
            global_card = global_card.child(h_seam(p));
        }
        global_card = global_card.child(bind_row(s, *slot, p, ty));
    }

    let hud_strip = style_card(
        row()
            .w_full()
            .px(15.0)
            .py(11.0)
            .gap(12.0)
            .center_y()
            .justify_between()
            .child(
                col()
                    .gap(2.0)
                    .child(text("After you capture").font(ty.body_medium).color(p.text))
                    .child(
                        text("Single-key actions while the preview is open")
                            .font(ty.meta)
                            .color(p.text_muted),
                    ),
            )
            .child(
                row()
                    .gap(8.0)
                    .center_y()
                    .child(
                        row()
                            .gap(5.0)
                            .center_y()
                            .child(keycap(&s.store.keybinds.display(BindSlot::HudNote), p, ty))
                            .child(text("Note").font(ty.meta).color(p.text_secondary)),
                    )
                    .child(
                        row()
                            .gap(5.0)
                            .center_y()
                            .child(keycap(&s.store.keybinds.display(BindSlot::HudTodo), p, ty))
                            .child(text("To-Do").font(ty.meta).color(p.text_secondary)),
                    )
                    .child(
                        row()
                            .gap(5.0)
                            .center_y()
                            .child(keycap(
                                &s.store.keybinds.display(BindSlot::HudAnnotate),
                                p,
                                ty,
                            ))
                            .child(text("Annotate").font(ty.meta).color(p.text_secondary)),
                    ),
            ),
        p,
    );

    col()
        .key("wizard-step-2")
        .w_full()
        .gap(16.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    col()
                        .gap(3.0)
                        .child(text("Set your shortcuts").font(ty.title).color(title_fg))
                        .child(
                            text("Click any keycap to rebind live. Press Esc to cancel.")
                                .font(ty.meta)
                                .color(sub_fg),
                        ),
                )
                .child(reset_btn),
        )
        .child(style_card(global_card, p))
        .child(hud_strip)
}

#[derive(Clone, Copy)]
struct WizardDemoSnap;

fn step_demo(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let title_fg = if s.theme == ThemePreset::MatteClay {
        p.header_text
    } else {
        p.text
    };
    let sub_fg = if s.theme == ThemePreset::MatteClay {
        p.header_muted
    } else {
        p.text_secondary
    };
    let dark = ThemePreset::Charcoal.palette();
    let demo = &s.wizard_demo;
    let demo_px: Pixels = demo_preview_thumb();

    let draggable_thumb = el()
        .key("wizard-demo-thumb")
        .size(72.0, 50.0)
        .radius(5.0)
        .continuous_corners()
        .clip_rounded(5.0)
        .fill(dark.well)
        .border(1.0, Color::WHITE.alpha(if demo.pulling { 0.24 } else { 0.14 }))
        .cursor(if demo.pulling {
            Cursor::Grabbing
        } else {
            Cursor::Grab
        })
        .hover_scale(1.05)
        .scale(if demo.pulling { 0.88 } else { 1.0 })
        .opacity(if demo.pulling {
            0.25
        } else if demo.dropped {
            0.55
        } else {
            1.0
        })
        .motion(SPRING_SNAPPY)
        .on_drag_payload(|_: &InboxState| Some(DragPayload::new(WizardDemoSnap)))
        .drag_preview(|_: &InboxState| {
            let px = demo_preview_thumb();
            el().size(72.0, 50.0)
                .radius(6.0)
                .continuous_corners()
                .clip_rounded(6.0)
                .border(1.0, Color::WHITE.alpha(0.30))
                .box_shadow(Shadow::core_animation(0.0, 8.0, 18.0, Color::BLACK.alpha(0.50)))
                .child(el().w_full().h_full().pixels_fit(&px, SurfaceFit::Fill))
        })
        .on_payload_drag_start(|st: &mut InboxState, _, _| {
            st.wizard_demo.pulling = true;
            st.wizard_demo.dropped = false;
        })
        .on_payload_drag_end(|st: &mut InboxState, outcome, _| {
            st.wizard_demo.pulling = false;
            st.wizard_demo.drop_hovered = false;
            if outcome != PayloadDragOutcome::Dropped {
                trigger_wizard_notch_shake(st);
            }
        })
        .child(el().w_full().h_full().pixels_fit(&demo_px, SurfaceFit::Fill));

    // Miniature MacBook notch interactive stage
    let notch_body = col()
        .w(376.0)
        .h(98.0)
        .corners([0.0, 0.0, 18.0, 18.0])
        .continuous_corners()
        .fill(Color::BLACK)
        .border_sides([0.0, 1.0, 1.0, 1.0], Color::WHITE.alpha(0.09))
        .box_shadow(Shadow::core_animation(0.0, 8.0, 20.0, Color::BLACK.alpha(0.45)))
        .child(
            row()
                .w_full()
                .h(26.0)
                .px(14.0)
                .center_y()
                .child(
                    text(if demo.pulling {
                        "Dragging"
                    } else if demo.dropped {
                        "Dropped"
                    } else {
                        "Copied"
                    })
                    .font(ty.small)
                    .color(if demo.pulling {
                        dark.text_secondary
                    } else {
                        dark.text
                    }),
                )
                .child(spacer())
                .child(
                    el().size(6.0, 6.0)
                        .radius(3.0)
                        .fill(Color::WHITE.alpha(0.09))
                        .border(1.0, Color::WHITE.alpha(0.14)),
                )
                .child(spacer())
                .child(text("840×520").font(ty.meta).color(dark.text_muted)),
        )
        .child(
            row()
                .w_full()
                .grow(1.0)
                .px(14.0)
                .pb(10.0)
                .gap(12.0)
                .center_y()
                .child(draggable_thumb)
                .child(
                    col()
                        .grow(1.0)
                        .items_center()
                        .justify_center()
                        .gap(6.0)
                        .child(
                            text(if demo.dropped {
                                "Pull again anytime"
                            } else {
                                "Grab thumbnail & drag down"
                            })
                            .font(ty.meta)
                            .color(dark.text_secondary),
                        )
                        .child(
                            row()
                                .gap(6.0)
                                .center()
                                .child(
                                    row()
                                        .h(22.0)
                                        .px(8.0)
                                        .gap(4.0)
                                        .center()
                                        .radius(R_CTRL)
                                        .fill(dark.primary_top)
                                        .child(
                                            text("Note")
                                                .font(ty.small)
                                                .color(dark.primary_text),
                                        )
                                        .child(
                                            text(s.store.keybinds.display(BindSlot::HudNote))
                                                .font(ty.small)
                                                .color(dark.primary_text.alpha(0.72)),
                                        ),
                                )
                                .child(
                                    row()
                                        .h(22.0)
                                        .px(8.0)
                                        .gap(4.0)
                                        .center()
                                        .radius(R_CTRL)
                                        .fill(dark.surface)
                                        .border(1.0, dark.border)
                                        .child(text("To-Do").font(ty.small).color(dark.text))
                                        .child(
                                            text(s.store.keybinds.display(BindSlot::HudTodo))
                                                .font(ty.small)
                                                .color(dark.text_muted),
                                        ),
                                )
                                .child(
                                    row()
                                        .h(22.0)
                                        .px(8.0)
                                        .gap(4.0)
                                        .center()
                                        .radius(R_CTRL)
                                        .fill(dark.surface)
                                        .border(1.0, dark.border)
                                        .child(text("Annotate").font(ty.small).color(dark.text))
                                        .child(
                                            text(s.store.keybinds.display(BindSlot::HudAnnotate))
                                                .font(ty.small)
                                                .color(dark.text_muted),
                                        ),
                                ),
                        ),
                ),
        );

    let notch_unit = row()
        .key("wizard-demo-notch")
        .items_start()
        .transform_matrix(demo_notch_matrix(demo.shake_progress, demo.pulling))
        .child(notch_ear(true))
        .child(notch_body)
        .child(notch_ear(false));

    // Mock app drop target right below the miniature notch
    let drop_border = if demo.drop_hovered {
        p.accent
    } else if demo.dropped {
        p.primary_top.alpha(0.65)
    } else {
        p.border_strong
    };
    let drop_fill = if demo.drop_hovered {
        p.surface_hover
    } else if demo.dropped {
        p.surface
    } else {
        p.well.alpha(0.75)
    };

    let dropped_px = demo.dropped_thumb.as_ref().unwrap_or(&demo_px);
    let dropped_title = demo
        .dropped_name
        .as_deref()
        .map(|n| format!("Dropped {n}"))
        .unwrap_or_else(|| "Dropped capture".into());

    let drop_inner: El = if demo.dropped {
        row()
            .w_full()
            .px(14.0)
            .gap(12.0)
            .center_y()
            .child(
                el().size(44.0, 30.0)
                    .radius(4.0)
                    .continuous_corners()
                    .clip_rounded(4.0)
                    .border(1.0, p.border_strong)
                    .child(el().w_full().h_full().pixels_fit(dropped_px, SurfaceFit::Fill)),
            )
            .child(
                col()
                    .grow(1.0)
                    .gap(2.0)
                    .child(
                        row()
                            .gap(6.0)
                            .center_y()
                            .child(icon_check(11.0, p.accent))
                            .child(text(dropped_title).font(ty.body_medium).color(p.text).truncate()),
                    )
                    .child(
                        text("Works in Slack, Mail, GitHub, Keynote, Notes, and Finder.")
                            .font(ty.meta)
                            .color(p.text_muted),
                    ),
            )
            .child(style_tactile_btn(
                row()
                    .key("wizard-demo-reset")
                    .role("button")
                    .h(24.0)
                    .px(9.0)
                    .center()
                    .press_scale(0.96)
                    .on_press(|st: &mut InboxState| st.wizard_demo.reset())
                    .child(text("Reset").font(ty.small).color(p.text)),
                p,
            ))
    } else {
        row()
            .gap(8.0)
            .center()
            .child(icon_plus(12.0, if demo.drop_hovered { p.accent } else { p.text_muted }))
            .child(
                text(if demo.drop_hovered {
                    "Release to drop screenshot"
                } else {
                    "Drop here to test — works from this demo or your real notch"
                })
                .font(ty.body_medium)
                .color(if demo.drop_hovered { p.text } else { p.text_secondary }),
            )
    };

    let drop_zone = row()
        .key("wizard-demo-dropzone")
        .w(440.0)
        .h(66.0)
        .center()
        .radius(R_CARD)
        .continuous_corners()
        .fill(drop_fill)
        .border(if demo.drop_hovered { 1.5 } else { 1.0 }, drop_border)
        .motion(SPRING_SNAPPY)
        // Accept the in-wizard demo thumbnail drag AND in-app real notch drags
        .accepts_payload(|_: &InboxState, payload: &DragPayload| {
            payload.is::<WizardDemoSnap>() || payload.is::<String>()
        })
        .on_payload_hover(|st: &mut InboxState, hover: &PayloadHover, _| {
            st.wizard_demo.drop_hovered = hover.over();
        })
        .on_payload_drop(|st: &mut InboxState, payload, _, _| {
            st.wizard_demo.drop_hovered = false;
            st.wizard_demo.pulling = false;
            st.wizard_demo.dropped = true;
            if let Some(path_str) = payload.downcast_ref::<String>() {
                let path = PathBuf::from(path_str);
                st.wizard_demo.dropped_name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned());
                st.wizard_demo.dropped_thumb = RgbaBuffer::from_png_file(&path).ok().map(|buf| {
                    let thumb = buf.thumbnail(160, 112);
                    let px = Pixels::new();
                    px.set(thumb.width, thumb.height, thumb.data);
                    px
                });
            } else {
                st.wizard_demo.dropped_thumb = None;
                st.wizard_demo.dropped_name = None;
            }
            trigger_wizard_notch_shake(st);
        })
        // Also accept REAL OS file drags pulled straight down from the real MacBook notch!
        .on_drop_hover(|st: &mut InboxState, over: bool, _: &mut Tx| {
            st.wizard_demo.drop_hovered = over;
        })
        .on_drop_files(|st: &mut InboxState, files: &[PathBuf], _: &mut Tx| {
            st.wizard_demo.drop_hovered = false;
            st.wizard_demo.pulling = false;
            st.wizard_demo.dropped = true;
            if let Some(first) = files.first() {
                st.wizard_demo.dropped_name = first
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned());
                st.wizard_demo.dropped_thumb = RgbaBuffer::from_png_file(first).ok().map(|buf| {
                    let thumb = buf.thumbnail(160, 112);
                    let px = Pixels::new();
                    px.set(thumb.width, thumb.height, thumb.data);
                    px
                });
            }
            trigger_wizard_notch_shake(st);
        })
        .child(drop_inner);

    // Framed mini desktop stage housing the live notch + drop zone
    let stage = style_card(
        col()
            .w_full()
            .h(232.0)
            .clip_rounded(R_CARD)
            .fill(Color::srgb(0x141416))
            .gradient(Color::srgb(0x1C1C1F), Color::srgb(0x121214))
            .items_center()
            .child(
                // Simulated subtle macOS top bar + flush notch
                el().w_full()
                    .h(112.0)
                    .child(
                        row()
                            .pin(Some(0.0), Some(0.0), Some(0.0), None)
                            .h(26.0)
                            .px(14.0)
                            .center_y()
                            .fill(Color::BLACK.alpha(0.32))
                            .child(text("").font(ty.meta).color(Color::WHITE.alpha(0.75)))
                            .child(spacer())
                            .child(text("9:41 AM").font(ty.meta).color(Color::WHITE.alpha(0.65))),
                    )
                    .child(col().w_full().items_center().child(notch_unit)),
            )
            .child(spacer())
            .child(drop_zone)
            .child(el().h(18.0)),
        p,
    );

    col()
        .key("wizard-step-3")
        .w_full()
        .gap(16.0)
        .child(
            col()
                .gap(3.0)
                .child(
                    text("Try pulling a capture out")
                        .font(ty.title)
                        .color(title_fg),
                )
                .child(
                    text("Drag the preview thumbnail from the notch and drop it below — or try a real capture.")
                        .font(ty.meta)
                        .color(sub_fg),
                ),
        )
        .child(stage)
}

pub fn onboarding_view(s: &InboxState, leading_inset: f32) -> El {
    let p = s.theme.palette();
    let ty = TypeScale::for_font(s.store.font);
    let is_clay = s.theme == ThemePreset::MatteClay;
    let step = s.onboarding_step.min(WIZARD_STEP_LABELS.len() - 1);

    let step_pills = WIZARD_STEP_LABELS.iter().enumerate().fold(
        row().gap(4.0).center_y(),
        |acc, (idx, label)| {
            let active = idx == step;
            let done = idx < step;
            let pill_bg = if active {
                if is_clay {
                    Color::WHITE.alpha(0.22)
                } else {
                    p.surface
                }
            } else {
                Color::TRANSPARENT
            };
            let pill_fg = if active {
                if is_clay { p.header_text } else { p.text }
            } else if done {
                if is_clay {
                    p.header_text.alpha(0.82)
                } else {
                    p.text_secondary
                }
            } else if is_clay {
                p.header_muted.alpha(0.72)
            } else {
                p.text_muted
            };
            acc.child(
                row()
                    .key(format!("wiz-tab-{idx}"))
                    .role("button")
                    .h(24.0)
                    .px(9.0)
                    .gap(5.0)
                    .center()
                    .radius(12.0)
                    .continuous_corners()
                    .fill(pill_bg)
                    .hover(if is_clay {
                        Color::WHITE.alpha(0.12)
                    } else {
                        p.surface_hover
                    })
                    .press_scale(0.97)
                    .motion(SPRING_SNAPPY)
                    .on_press(move |st: &mut InboxState| {
                        st.recording_bind = None;
                        st.onboarding_step = idx;
                    })
                    .child(
                        el().size(5.0, 5.0).radius(2.5).fill(if active {
                            if is_clay { p.header_text } else { p.primary_top }
                        } else if done {
                            pill_fg.alpha(0.75)
                        } else {
                            pill_fg.alpha(0.35)
                        }),
                    )
                    .child(text(*label).font(ty.small).color(pill_fg)),
            )
        },
    );

    let skip_fg = if is_clay { p.header_muted } else { p.text_muted };
    let side_w = leading_inset.max(76.0);
    let top_bar = row()
        .key("wizard-header")
        .w_full()
        .h(46.0)
        .px(16.0)
        .center_y()
        .fill(p.header_bg)
        .window_drag()
        .child(el().w(side_w).h(1.0))
        .child(spacer())
        .child(step_pills)
        .child(spacer())
        .child(
            row()
                .w(side_w)
                .justify_end()
                .center_y()
                .child(
                    row()
                        .key("wizard-skip")
                        .role("button")
                        .h(26.0)
                        .px(9.0)
                        .center()
                        .radius(R_CTRL)
                        .hover(if is_clay {
                            Color::WHITE.alpha(0.14)
                        } else {
                            p.surface_hover
                        })
                        .on_press(|st: &mut InboxState| st.complete_onboarding())
                        .child(text("Skip").font(ty.small).color(skip_fg)),
                ),
        );

    let swap = Transition::opacity()
        .combined(Transition::offset(0.0, 4.0))
        .combined(Transition::scale(0.99));

    let body_step = match step {
        0 => step_welcome(s, p, ty),
        1 => step_placement(s, p, ty),
        2 => step_shortcuts(s, p, ty),
        _ => step_demo(s, p, ty),
    };

    let mut nav_left = row().gap(10.0).center_y();
    if step > 0 {
        nav_left = nav_left.child(style_tactile_btn(
            row()
                .key("wizard-back")
                .role("button")
                .h(30.0)
                .px(11.0)
                .gap(5.0)
                .center()
                .press_scale(0.97)
                .on_press(|st: &mut InboxState| {
                    st.recording_bind = None;
                    st.onboarding_step = st.onboarding_step.saturating_sub(1);
                })
                .child(icon_arrow_left(12.0, p.text_secondary))
                .child(text("Back").font(ty.label).color(p.text)),
            p,
        ));
    } else {
        let ver_fg = if is_clay {
            p.header_muted.alpha(0.75)
        } else {
            p.text_muted.alpha(0.75)
        };
        nav_left = nav_left.child(text(format!("Blurb {APP_VERSION}")).font(ty.meta).color(ver_fg));
    }

    let mut nav_right = row().gap(8.0).center_y();
    if step + 1 < WIZARD_STEP_LABELS.len() {
        nav_right = nav_right.child(style_primary_btn(
            row()
                .key("wizard-next")
                .role("button")
                .h(30.0)
                .px(15.0)
                .center()
                .press_scale(0.97)
                .on_press(|st: &mut InboxState| {
                    st.recording_bind = None;
                    st.onboarding_step = (st.onboarding_step + 1).min(WIZARD_STEP_LABELS.len() - 1);
                })
                .child(text("Continue").font(ty.label).color(p.primary_text)),
            p,
        ));
    } else {
        let cap_label = format!("Try Capture ({})", s.store.keybinds.display(BindSlot::Capture));
        nav_right = nav_right
            .child(style_tactile_btn(
                row()
                    .key("wizard-try-snap")
                    .role("button")
                    .h(30.0)
                    .px(12.0)
                    .gap(6.0)
                    .center()
                    .press_scale(0.97)
                    .on_press(|st: &mut InboxState| {
                        let handles = st.handles.clone();
                        st.complete_onboarding();
                        trigger_screen_capture(&handles);
                    })
                    .child(icon_camera(12.5, p.text_secondary))
                    .child(text(cap_label).font(ty.label).color(p.text)),
                p,
            ))
            .child(style_primary_btn(
                row()
                    .key("wizard-finish")
                    .role("button")
                    .h(30.0)
                    .px(15.0)
                    .center()
                    .press_scale(0.97)
                    .on_press(|st: &mut InboxState| st.complete_onboarding())
                    .child(text("Start Using Blurb").font(ty.label).color(p.primary_text)),
                p,
            ));
    }

    let footer = row()
        .key("wizard-footer")
        .w_full()
        .px(26.0)
        .py(14.0)
        .center_y()
        .justify_between()
        .child(nav_left)
        .child(nav_right);

    let mut content = col()
        .key("wizard-root")
        .w_full()
        .h_full()
        .child(top_bar)
        .child(header_divider(s.theme, p))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(26.0)
                .py(20.0)
                .justify_center()
                .transition(swap)
                .child(body_step),
        );

    if let Some(msg) = &s.banner {
        content = content
            .child(h_seam(p))
            .child(banner_bar(
                "dismiss-wizard-banner",
                26.0,
                msg,
                p,
                ty,
                |st: &mut InboxState| st.banner = None,
            ));
    }

    content = content.child(h_seam(p)).child(footer);

    el().w_full()
        .h_full()
        .fill(p.bg_bot)
        .gradient(p.bg_top, p.bg_bot)
        .child(grain_overlay(p))
        .child(content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, OnceLock};
    use rune::{Env, Runtime};

    #[test]
    fn wizard_demo_drag_and_drop_works() {
        let mut st = InboxState::from_store(Default::default(), Arc::new(OnceLock::new()));
        st.show_onboarding = true;
        st.onboarding_step = 3;
        let mut rt = Runtime::new(st, |s, _| onboarding_view(s, 0.0), (720.0, 540.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let src = rt.find("wizard-demo-thumb").expect("thumb found");
        let dst = rt.find("wizard-demo-dropzone").expect("dropzone found");
        rt.pointer_move(src.0, src.1);
        rt.pointer_down(src.0, src.1);
        rt.frame(0.016);
        rt.pointer_move(src.0, src.1 + 15.0);
        rt.frame(0.032);
        let pulling_mid = rt.state.wizard_demo.pulling;
        rt.pointer_move(dst.0, dst.1);
        rt.frame(0.048);
        let hovered_dst = rt.state.wizard_demo.drop_hovered;
        rt.pointer_up(dst.0, dst.1);
        rt.frame(0.064);
        assert!(
            pulling_mid && hovered_dst && rt.state.wizard_demo.dropped,
            "src={src:?} dst={dst:?} pulling_mid={pulling_mid} hovered_dst={hovered_dst} dropped={}",
            rt.state.wizard_demo.dropped
        );
    }

    #[test]
    fn wizard_demo_accepts_external_os_file_drop() {
        let mut st = InboxState::from_store(Default::default(), Arc::new(OnceLock::new()));
        st.show_onboarding = true;
        st.onboarding_step = 3;
        let mut rt = Runtime::new(st, |s, _| onboarding_view(s, 0.0), (720.0, 540.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let dst = rt.find("wizard-demo-dropzone").expect("dropzone found");
        rt.drag_files(vec![PathBuf::from("/tmp/capture-1.png")], Some(dst));
        rt.frame(0.016);
        assert!(rt.state.wizard_demo.drop_hovered);
        rt.drop_files(vec![PathBuf::from("/tmp/capture-1.png")], Some(dst));
        rt.frame(0.032);
        assert!(rt.state.wizard_demo.dropped);
        assert_eq!(rt.state.wizard_demo.dropped_name.as_deref(), Some("capture-1.png"));
    }
}
