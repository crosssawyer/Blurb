//! Headless `--snap` visual regression scenes and synthetic fixtures for Blurb.
//!
//! Kept isolated from production runtime & state modules so visual testing
//! never bloats or complicates live code paths.

use rune::{
    Color, El, Pixels, Shadow, SurfaceFit, SystemMaterial, TextEdit, col, el, row, spacer, text,
};

use crate::imaging::synthetic_demo_screen;
use crate::model::{
    Annotation, CaptureItem, FontPreset, HudDensity, HudFinish, HudPosition, Keybinds,
    NotchGeometry, StoreData, ToolKind, unix_now,
};
use crate::ui::actions::{InboxState, PreviewScene, begin_annotate_in_inbox};
use crate::ui::capture_overlay::{CaptureOverlayState, capture_hint_pill};
use crate::ui::icons::icon_close;
use crate::ui::materials::{finish_bottom_rim, material_layer};
use crate::ui::notch::{
    NotchMode, NotchState, notch_bubble_matrix, notch_dimensions, notch_ear,
    notch_popout_dimensions, notch_scene_backdrop, pull_tension_layer,
};
use crate::ui::pin_overlay::{PinOverlayState, pin_card_content};
use crate::ui::settings::SettingsTab;
use crate::updates::ReleaseUpdate;
use crate::ui::theme::{
    R_CARD, R_CTRL, R_FRAME, ThemePreset, TypeScale, chassis_shadow_ambient,
    chassis_shadow_contact, font_mono_default, grain_overlay, h_seam,
    inset_recess, inset_top_light, keycap, style_primary_btn, style_tactile_btn, v_seam,
};

pub type SceneEntry = (&'static str, fn(&mut InboxState));

pub const PREVIEW_SCENES: &[SceneEntry] = &[
    ("inbox", |s| {
        s.theme = ThemePreset::Charcoal;
        populate_demo_data(s);
    }),
    ("wizard-1", |s| {
        s.theme = ThemePreset::Charcoal;
        populate_demo_data(s);
        s.show_onboarding = true;
        s.onboarding_step = 0;
    }),
    ("wizard-2", |s| {
        s.theme = ThemePreset::Charcoal;
        populate_demo_data(s);
        s.hud_position = HudPosition::Notch;
        s.show_onboarding = true;
        s.onboarding_step = 1;
    }),
    ("wizard-3", |s| {
        s.theme = ThemePreset::Charcoal;
        populate_demo_data(s);
        s.show_onboarding = true;
        s.onboarding_step = 2;
    }),
    ("wizard-4", |s| {
        s.theme = ThemePreset::Charcoal;
        populate_demo_data(s);
        s.show_onboarding = true;
        s.onboarding_step = 3;
    }),
    ("inbox-update", |s| {
        s.theme = ThemePreset::Charcoal;
        populate_demo_data(s);
        s.available_update = Some(ReleaseUpdate {
            version: "0.3.0".into(),
            tag: "v0.3.0".into(),
            url: "https://github.com/crosssawyer/Blurb/releases/tag/v0.3.0".into(),
        });
    }),
    ("inbox-geist", |s| {
        s.theme = ThemePreset::Charcoal;
        populate_demo_data(s);
        s.store.font = FontPreset::Geist;
    }),
    ("inbox-stone", |s| {
        s.theme = ThemePreset::Stone;
        populate_demo_data(s);
    }),
    ("inbox-clay", |s| {
        s.theme = ThemePreset::MatteClay;
        populate_demo_data(s);
    }),
    ("settings", |s| {
        s.theme = ThemePreset::Charcoal;
        populate_demo_data(s);
        s.show_settings = true;
        s.settings_tab = SettingsTab::General;
    }),
    ("settings-appearance", |s| {
        s.theme = ThemePreset::Charcoal;
        populate_demo_data(s);
        s.show_settings = true;
        s.settings_tab = SettingsTab::Appearance;
    }),
    ("settings-storage", |s| {
        s.theme = ThemePreset::Charcoal;
        populate_demo_data(s);
        s.show_settings = true;
        s.settings_tab = SettingsTab::Storage;
    }),
    ("settings-shortcuts", |s| {
        s.theme = ThemePreset::Charcoal;
        populate_demo_data(s);
        s.show_settings = true;
        s.settings_tab = SettingsTab::Shortcuts;
    }),
    ("settings-clay", |s| {
        s.theme = ThemePreset::MatteClay;
        populate_demo_data(s);
        s.show_settings = true;
        s.settings_tab = SettingsTab::Appearance;
    }),
    ("settings-search", |s| {
        s.theme = ThemePreset::Charcoal;
        populate_demo_data(s);
        s.show_settings = true;
        s.settings_search = TextEdit::new("notch");
        s.settings_search.focused = true;
    }),
    ("settings-search-empty", |s| {
        s.theme = ThemePreset::Charcoal;
        populate_demo_data(s);
        s.show_settings = true;
        s.settings_search = TextEdit::new("bluetooth");
        s.settings_search.focused = true;
    }),
    ("settings-search-clay", |s| {
        s.theme = ThemePreset::MatteClay;
        populate_demo_data(s);
        s.show_settings = true;
        s.settings_search = TextEdit::new("sound");
        s.settings_search.focused = true;
    }),
    ("notch-idle", |s| {
        setup_notch_scene(s, PreviewScene::NotchIdle, NotchMode::Idle, ThemePreset::Charcoal, HudPosition::Bottom, HudDensity::Standard)
    }),
    ("notch-hover", |s| {
        setup_notch_scene(s, PreviewScene::NotchHover, NotchMode::Hover, ThemePreset::Charcoal, HudPosition::Bottom, HudDensity::Standard)
    }),
    ("notch-captured", |s| {
        setup_notch_scene(s, PreviewScene::NotchCaptured, NotchMode::Captured, ThemePreset::Charcoal, HudPosition::Bottom, HudDensity::Standard)
    }),
    ("notch-captured-compact", |s| {
        setup_notch_scene(s, PreviewScene::NotchCaptured, NotchMode::Captured, ThemePreset::Charcoal, HudPosition::Bottom, HudDensity::Compact)
    }),
    ("notch-captured-clay", |s| {
        setup_notch_scene(s, PreviewScene::NotchCaptured, NotchMode::Captured, ThemePreset::MatteClay, HudPosition::Bottom, HudDensity::Compact)
    }),
    // Authentic MacBook hardware Notch Pop-Out & floating Top scenes
    ("notch-top", |s| {
        setup_notch_scene(s, PreviewScene::NotchCaptured, NotchMode::Captured, ThemePreset::Charcoal, HudPosition::Top, HudDensity::Standard)
    }),
    ("notch-popout", |s| {
        setup_notch_scene(s, PreviewScene::NotchCaptured, NotchMode::Captured, ThemePreset::Charcoal, HudPosition::Notch, HudDensity::Standard)
    }),
    ("notch-pop", |s| {
        setup_notch_scene(s, PreviewScene::NotchCaptured, NotchMode::Captured, ThemePreset::Charcoal, HudPosition::Notch, HudDensity::Standard);
        if let Some(ns) = &mut s.preview_notch {
            ns.pulling_thumb = true;
            ns.pull_delta = [-12.0, 28.0];
        }
    }),
    ("notch-popout-compact", |s| {
        setup_notch_scene(s, PreviewScene::NotchCaptured, NotchMode::Captured, ThemePreset::Charcoal, HudPosition::Notch, HudDensity::Compact)
    }),
    ("notch-popout-note", |s| {
        setup_notch_scene(s, PreviewScene::NotchNote, NotchMode::NoteComposer, ThemePreset::Charcoal, HudPosition::Notch, HudDensity::Standard)
    }),
    ("notch-note", |s| {
        setup_notch_scene(s, PreviewScene::NotchNote, NotchMode::NoteComposer, ThemePreset::Charcoal, HudPosition::Bottom, HudDensity::Standard)
    }),
    ("notch-agent", |s| {
        setup_notch_scene(
            s,
            PreviewScene::NotchAgent,
            NotchMode::Toast {
                message: "Triaged 3 captures".into(),
                is_agent: true,
            },
            ThemePreset::Charcoal,
            HudPosition::Notch,
            HudDensity::Standard,
        )
    }),
    ("capture", |s| {
        setup_capture_scene(s, HudFinish::Clean);
    }),
    ("capture-afterburner", |s| {
        setup_capture_scene(s, HudFinish::TitaniumAfterburner);
    }),
    ("capture-caustic", |s| {
        setup_capture_scene(s, HudFinish::MetallicCaustic);
    }),
    ("notch-afterburner", |s| {
        setup_notch_scene(s, PreviewScene::NotchCaptured, NotchMode::Captured, ThemePreset::Charcoal, HudPosition::Notch, HudDensity::Standard);
        if let Some(ns) = &mut s.preview_notch {
            ns.finish = HudFinish::TitaniumAfterburner;
        }
    }),
    ("notch-caustic", |s| {
        setup_notch_scene(s, PreviewScene::NotchCaptured, NotchMode::Captured, ThemePreset::Charcoal, HudPosition::Notch, HudDensity::Standard);
        if let Some(ns) = &mut s.preview_notch {
            ns.finish = HudFinish::MetallicCaustic;
        }
    }),
    ("annotate", |s| {
        s.theme = ThemePreset::Charcoal;
        populate_demo_data(s);
        begin_annotate_in_inbox(s, 4);
        if let Some(ann) = &mut s.annotating {
            ann.annotations = vec![
                Annotation { kind: ToolKind::Arrow, x0: 0.25, y0: 0.28, x1: 0.48, y1: 0.44 },
                Annotation { kind: ToolKind::Rect, x0: 0.44, y0: 0.36, x1: 0.68, y1: 0.62 },
                Annotation { kind: ToolKind::Blur, x0: 0.16, y0: 0.46, x1: 0.40, y1: 0.72 },
                Annotation { kind: ToolKind::Highlight, x0: 0.18, y0: 0.20, x1: 0.56, y1: 0.25 },
            ];
            ann.refresh_blur_preview();
        }
    }),
    ("pin-overlay", |s| {
        s.theme = ThemePreset::Charcoal;
        let mut pin = PinOverlayState::new(
            ThemePreset::Charcoal,
            FontPreset::GeistSf,
            crate::model::PinDock::TopLeft,
            crate::model::PinStyle::Clean,
            5,
            s.handles.clone(),
        );
        for (idx, dims) in [(1u64, (900, 560)), (2u64, (920, 580)), (4u64, (960, 600))] {
            let demo = synthetic_demo_screen(dims.0, dims.1);
            let px = Pixels::new();
            px.set(demo.width, demo.height, demo.data);
            pin.push_capture(Some(idx), format!("/tmp/demo-snap-{idx}.png"), px, dims);
        }
        pin.hovered = true;
        s.preview = PreviewScene::PinOverlay;
        s.preview_pin = Some(pin);
    }),
    ("pin-overlay-clean", |s| {
        s.theme = ThemePreset::Charcoal;
        let mut pin = PinOverlayState::new(
            ThemePreset::Charcoal,
            FontPreset::GeistSf,
            crate::model::PinDock::TopLeft,
            crate::model::PinStyle::Clean,
            5,
            s.handles.clone(),
        );
        for (idx, dims) in [(1u64, (900, 560)), (2u64, (920, 580)), (4u64, (960, 600))] {
            let demo = synthetic_demo_screen(dims.0, dims.1);
            let px = Pixels::new();
            px.set(demo.width, demo.height, demo.data);
            pin.push_capture(Some(idx), format!("/tmp/demo-snap-{idx}.png"), px, dims);
        }
        pin.hovered = false;
        s.preview = PreviewScene::PinOverlay;
        s.preview_pin = Some(pin);
    }),
    ("pin-overlay-framed", |s| {
        s.theme = ThemePreset::Charcoal;
        let mut pin = PinOverlayState::new(
            ThemePreset::Charcoal,
            FontPreset::GeistSf,
            crate::model::PinDock::TopLeft,
            crate::model::PinStyle::Framed,
            5,
            s.handles.clone(),
        );
        for (idx, dims) in [(1u64, (900, 560)), (2u64, (920, 580)), (4u64, (960, 600))] {
            let demo = synthetic_demo_screen(dims.0, dims.1);
            let px = Pixels::new();
            px.set(demo.width, demo.height, demo.data);
            pin.push_capture(Some(idx), format!("/tmp/demo-snap-{idx}.png"), px, dims);
        }
        pin.hovered = true;
        s.preview = PreviewScene::PinOverlay;
        s.preview_pin = Some(pin);
    }),
];

pub fn render_preview_if_active(s: &InboxState) -> Option<El> {
    match s.preview {
        PreviewScene::NotchIdle
        | PreviewScene::NotchHover
        | PreviewScene::NotchCaptured
        | PreviewScene::NotchNote
        | PreviewScene::NotchAgent => s.preview_notch.as_ref().map(|ns| {
            let pill = if ns.position == HudPosition::Notch {
                render_notch_popout_preview(ns)
            } else {
                render_floating_preview(ns)
            };
            notch_scene_backdrop(pill, ns.theme, ns.position, ns.geom)
        }),
        PreviewScene::CaptureOverlay => s.preview_capture.as_ref().map(render_capture_preview),
        PreviewScene::PinOverlay => s.preview_pin.as_ref().map(render_pin_preview),
        PreviewScene::None => None,
    }
}

fn populate_demo_data(s: &mut InboxState) {
    let demo = synthetic_demo_screen(960, 600);
    let thumb_buf = demo.thumbnail(160, 112);
    let thumb_px = Pixels::new();
    thumb_px.set(thumb_buf.width, thumb_buf.height, thumb_buf.data);

    let now = unix_now();
    s.show_onboarding = false;
    s.storage_stats = (2, 428_032);
    s.store = StoreData {
        next_id: 5,
        hud_position: HudPosition::Bottom,
        hud_density: HudDensity::Standard,
        hud_finish: HudFinish::Clean,
        capture_ui_style: crate::model::CaptureUiStyle::Hud,
        pin_dock: crate::model::PinDock::TopLeft,
        pin_style: crate::model::PinStyle::Clean,
        theme: s.theme.as_str().to_owned(),
        font: FontPreset::GeistSf,
        auto_hide_secs: 5,
        auto_copy: true,
        haptics_enabled: true,
        sound_enabled: true,
        sound_volume: 75,
        sound_profile: crate::model::SoundProfile::Classic,
        experimental_pin: false,
        show_in_dock: true,
        retention_days: 7,
        onboarding_done: true,
        keybinds: Keybinds::default(),
        items: vec![
            CaptureItem {
                id: 4,
                blurb: "Check PTC corridor telemetry spike near MP 142 before Thursday sync #rail #exec".into(),
                is_todo: true,
                done: false,
                tags: vec!["rail".into(), "exec".into()],
                created_unix: now.saturating_sub(180),
                source_app: Some("Signal Monitor".into()),
                image_path: Some("/tmp/demo-snap.png".into()),
                raw_image_path: Some("/tmp/demo-snap.png".into()),
                image_width: 960,
                image_height: 600,
                annotations: Vec::new(),
                agent_notes: Some("Cross-checked logs: spike correlates with wayside relay handoff at 14:22.".into()),
            },
            CaptureItem {
                id: 3,
                blurb: "Redact employee SSNs on Q1 onboarding export before sharing with HR leads #hr".into(),
                is_todo: true,
                done: false,
                tags: vec!["hr".into()],
                created_unix: now.saturating_sub(2400),
                source_app: Some("Chrome".into()),
                image_path: Some("/tmp/demo-snap.png".into()),
                raw_image_path: Some("/tmp/demo-snap.png".into()),
                image_width: 840,
                image_height: 520,
                annotations: Vec::new(),
                agent_notes: None,
            },
            CaptureItem {
                id: 2,
                blurb: "Ask R&D team if Rune headless PNG checks can replace WPF UI tests #rd".into(),
                is_todo: true,
                done: false,
                tags: vec!["rd".into()],
                created_unix: now.saturating_sub(7200),
                source_app: Some("HUD".into()),
                image_path: None,
                raw_image_path: None,
                image_width: 0,
                image_height: 0,
                annotations: Vec::new(),
                agent_notes: None,
            },
            CaptureItem {
                id: 1,
                blurb: "Send telemetry demo clip to leadership sync #exec #rail".into(),
                is_todo: true,
                done: true,
                tags: vec!["exec".into(), "rail".into()],
                created_unix: now.saturating_sub(42_000),
                source_app: Some("HUD".into()),
                image_path: None,
                raw_image_path: None,
                image_width: 0,
                image_height: 0,
                annotations: Vec::new(),
                agent_notes: None,
            },
        ],
    };
    s.thumbs.insert(4, thumb_px.clone());
    s.thumbs.insert(3, thumb_px);
    s.rebuild_filtered_cache();
}

fn setup_notch_scene(
    s: &mut InboxState,
    scene: PreviewScene,
    mode: NotchMode,
    theme: ThemePreset,
    position: HudPosition,
    density: HudDensity,
) {
    let demo = synthetic_demo_screen(960, 600);
    let thumb = demo.thumbnail(160, 112);
    let px = Pixels::new();
    px.set(thumb.width, thumb.height, thumb.data);

    let geom = NotchGeometry {
        width: 192.0,
        height: 32.0,
        has_hardware_notch: true,
    };

    let mut ns = NotchState::new_preview(
        3,
        theme,
        FontPreset::GeistSf,
        position,
        density,
        5,
        geom,
        Keybinds::default(),
        s.handles.clone(),
    );
    ns.mode = mode;
    ns.last_capture_id = Some(4);
    ns.last_capture_dims = (840, 520);
    ns.last_capture_app = Some("Chrome".into());
    ns.last_thumb = Some(px);
    ns.note_input = TextEdit::new("Follow up on PTC telemetry spike at MP 142 #rail #exec");
    s.theme = theme;
    s.preview = scene;
    s.preview_notch = Some(ns);
}

fn render_notch_popout_preview(ns: &NotchState) -> El {
    let p = ThemePreset::Charcoal.palette();
    let ty = TypeScale::for_font(ns.font);
    let nw = ns.geom.width;
    let nh = ns.geom.height;
    let (w, h, r_bot) = notch_popout_dimensions(&ns.mode, ns.density, ns.geom, ns.experimental_pin);

    let thumb = |tw: f32, th: f32| {
        let active = ns.pulling_thumb || ns.dragging_thumb;
        let base = el()
            .size(tw, th)
            .radius(5.0)
            .continuous_corners()
            .clip_rounded(5.0)
            .fill(p.well)
            .border(1.0, p.border)
            .scale(if active { 0.90 } else { 1.0 })
            .opacity(if ns.pulling_thumb {
                0.20
            } else if ns.dragging_thumb {
                0.28
            } else {
                1.0
            });
        if let Some(px) = &ns.last_thumb {
            base.child(el().w_full().h_full().pixels_fit(px, SurfaceFit::Fill))
        } else {
            base
        }
    };

    // Subtle faint camera lens dot ONLY in headless preview so you can verify camera clearance visually!
    let camera_gap = row()
        .w(nw)
        .h(nh)
        .center()
        .child(
            el().size(7.0, 7.0)
                .radius(3.5)
                .fill(Color::WHITE.alpha(0.08))
                .border(1.0, Color::WHITE.alpha(0.14)),
        );

    let inner = match &ns.mode {
        NotchMode::Captured if ns.density == HudDensity::Compact => row()
            .w_full()
            .h_full()
            .px(12.0)
            .center_y()
            .child(
                row()
                    .grow(1.0)
                    .center_y()
                    .gap(8.0)
                    .child(thumb(26.0, 19.0))
                    .child(text("Copied").font(ty.label).color(p.text)),
            )
            .child(camera_gap)
            .child(
                row()
                    .grow(1.0)
                    .justify_end()
                    .center_y()
                    .gap(5.0)
                    .child(style_primary_btn(
                        row().size(22.0, 22.0).center()
                            .child(text("N").font(ty.small).color(p.primary_text)),
                        p,
                    ))
                    .child(style_tactile_btn(
                        row().size(22.0, 22.0).center()
                            .child(text("T").font(ty.small).color(p.text)),
                        p,
                    ))
                    .child(style_tactile_btn(
                        row().size(22.0, 22.0).center()
                            .child(text("A").font(ty.small).color(p.text)),
                        p,
                    ))
                    .children(ns.experimental_pin.then(|| {
                        style_tactile_btn(
                            row().size(22.0, 22.0).center()
                                .child(text("P").font(ty.small).color(p.text)),
                            p,
                        )
                    }))
                    .child(
                        row().size(20.0, 22.0).center()
                            .child(icon_close(10.0, p.text_muted)),
                    ),
            ),
        NotchMode::Captured => col()
            .w_full()
            .h_full()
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
                                text(if ns.dragging_thumb {
                                    "Dragging"
                                } else {
                                    "Copied"
                                })
                                .font(ty.label)
                                .color(if ns.dragging_thumb { p.text_secondary } else { p.text }),
                            ),
                    )
                    .child(camera_gap)
                    .child(
                        row()
                            .grow(1.0)
                            .justify_end()
                            .center_y()
                            .gap(6.0)
                            .child(text("840×520").font(ty.meta).color(p.text_muted))
                            .child(row().size(20.0, 20.0).center().child(icon_close(10.0, p.text_muted))),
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
                    .child(thumb(72.0, 52.0))
                    .child(
                        col()
                            .grow(1.0)
                            .h_fit()
                            .items_center()
                            .justify_center()
                            .gap(8.0)
                            .child(text("Captured from Chrome").font(ty.meta).color(p.text_secondary))
                            .child(
                                row()
                                    .gap(7.0)
                                    .center()
                                    .child(style_primary_btn(
                                        row().h(26.0).px(10.0).gap(5.0).center()
                                            .child(text("Note").font(ty.small).color(p.primary_text))
                                            .child(text("N").font(ty.small).color(p.primary_text.alpha(0.72))),
                                        p,
                                    ))
                                    .child(style_tactile_btn(
                                        row().h(26.0).px(10.0).gap(5.0).center()
                                            .child(text("To-Do").font(ty.small).color(p.text))
                                            .child(text("T").font(ty.small).color(p.text_muted)),
                                        p,
                                    ))
                                    .child(style_tactile_btn(
                                        row().h(26.0).px(10.0).gap(5.0).center()
                                            .child(text("Annotate").font(ty.small).color(p.text))
                                            .child(text("A").font(ty.small).color(p.text_muted)),
                                        p,
                                    ))
                                    .children(ns.experimental_pin.then(|| {
                                        style_tactile_btn(
                                            row().h(26.0).px(10.0).gap(5.0).center()
                                                .child(text("Pin").font(ty.small).color(p.text))
                                                .child(text("P").font(ty.small).color(p.text_muted)),
                                            p,
                                        )
                                    })),
                            ),
                    ),
            ),
        NotchMode::NoteComposer => col()
            .w_full()
            .h_full()
            .child(
                row()
                    .w_full()
                    .h(nh)
                    .px(16.0)
                    .center_y()
                    .child(row().grow(1.0).center_y().child(text("Add Note").font(ty.label).color(p.text)))
                    .child(camera_gap)
                    .child(row().grow(1.0).justify_end().center_y().child(keycap("Esc", p, ty))),
            )
            .child(
                row()
                    .w_full()
                    .px(16.0)
                    .pt(6.0)
                    .gap(12.0)
                    .center_y()
                    .child(thumb(62.0, 44.0))
                    .child(
                        row()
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
                            .child(text(&ns.note_input.text).font(ty.body).color(p.text).truncate()),
                    ),
            )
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
                        row().h(26.0).px(10.0).center().radius(R_CTRL)
                            .child(text("Cancel").font(ty.label).color(p.text_secondary)),
                    )
                    .child(style_primary_btn(
                        row().h(26.0).px(13.0).center()
                            .child(text("Save").font(ty.label).color(p.primary_text)),
                        p,
                    )),
            ),
        NotchMode::Toast { message, .. } => col()
            .w_full()
            .h_full()
            .child(row().w_full().h(nh).center().child(camera_gap))
            .child(
                row()
                    .w_full()
                    .grow(1.0)
                    .px(18.0)
                    .pb(6.0)
                    .center()
                    .child(text(message.clone()).font(ty.body_medium).color(p.text).truncate()),
            ),
        _ => el().w_full().h_full(),
    };

    let mut body = el()
        .size(w, h)
        .corners([0.0, 0.0, r_bot, r_bot])
        .continuous_corners()
        .clip_corners([0.0, 0.0, r_bot, r_bot])
        .fill(Color::BLACK)
        .border_sides(
            [0.0, 1.0, 1.0, 1.0],
            if ns.finish == HudFinish::Clean {
                Color::WHITE.alpha(0.08)
            } else {
                finish_bottom_rim(ns.finish)
            },
        )
        .box_shadow(Shadow::core_animation(0.0, 10.0, 24.0, Color::BLACK.alpha(0.45)));
    if let Some(mat) = material_layer(
        "preview-notch-material",
        ns.finish,
        None,
        None,
        1.0,
        0.88,
        false,
        [0.0, 0.0, r_bot, r_bot],
    ) {
        body = body.child(mat.mask_linear(
            std::f32::consts::PI,
            [(0.0, 0.0), (0.32, 1.0), (1.0, 1.0)],
        ));
    }
    let body = body.child(inner);

    let mut root = el().w_full().h_full().child(
        col()
            .w_full()
            .grow(1.0)
            .items_center()
            .child(
                row()
                    .items_start()
                    .transform_matrix(notch_bubble_matrix(ns))
                    .child(notch_ear(true))
                    .child(body)
                    .child(notch_ear(false)),
            ),
    );
    if let Some(pull) = pull_tension_layer(ns, p) {
        root = root.child(pull);
    }
    root
}

fn render_floating_preview(ns: &NotchState) -> El {
    let p = ns.theme.palette();
    let ty = TypeScale::for_font(ns.font);
    let (w, h) = notch_dimensions(&ns.mode, ns.density, ns.experimental_pin);

    let thumb = |tw: f32, th: f32| {
        let active = ns.pulling_thumb || ns.dragging_thumb;
        let base = el()
            .size(tw, th)
            .radius(5.0)
            .continuous_corners()
            .clip_rounded(5.0)
            .fill(p.well)
            .border(1.0, p.border)
            .scale(if active { 0.90 } else { 1.0 })
            .opacity(if ns.pulling_thumb {
                0.20
            } else if ns.dragging_thumb {
                0.28
            } else {
                1.0
            });
        if let Some(px) = &ns.last_thumb {
            base.child(el().w_full().h_full().pixels_fit(px, SurfaceFit::Fill))
        } else {
            base
        }
    };

    let inner = match &ns.mode {
        NotchMode::Idle => row()
            .w_full()
            .h_full()
            .px(12.0)
            .gap(8.0)
            .center()
            .child(text("Blurb").font(ty.body_medium).color(p.text))
            .child(keycap("⌥⇧S", p, ty)),
        NotchMode::Hover => row()
            .w_full()
            .h_full()
            .padding(4.0)
            .gap(4.0)
            .center()
            .child(
                row().grow(1.0).h_full().px(12.0).center().radius(R_CTRL).fill(p.surface)
                    .child(text("Snap").font(ty.label).color(p.text)),
            )
            .child(v_seam(p, 16.0))
            .child(
                row().grow(1.0).h_full().px(12.0).center().radius(R_CTRL)
                    .child(text("Note").font(ty.label).color(p.text)),
            )
            .child(v_seam(p, 16.0))
            .child(
                row().grow(1.0).h_full().px(12.0).center().radius(R_CTRL)
                    .child(text("Inbox").font(ty.label).color(p.text)),
            ),
        NotchMode::Captured if ns.density == HudDensity::Compact => row()
            .w_full()
            .h_full()
            .px(10.0)
            .gap(10.0)
            .center()
            .child(thumb(32.0, 24.0))
            .child(text("Copied").font(ty.body_medium).color(p.text))
            .child(v_seam(p, 16.0))
            .child(
                row()
                    .gap(5.0)
                    .center()
                    .child(style_primary_btn(
                        row().size(24.0, 24.0).center()
                            .child(text("N").font(ty.small).color(p.primary_text)),
                        p,
                    ))
                    .child(style_tactile_btn(
                        row().size(24.0, 24.0).center()
                            .child(text("T").font(ty.small).color(p.text)),
                        p,
                    ))
                    .child(style_tactile_btn(
                        row().size(24.0, 24.0).center()
                            .child(text("A").font(ty.small).color(p.text)),
                        p,
                    ))
                    .children(ns.experimental_pin.then(|| {
                        style_tactile_btn(
                            row().size(24.0, 24.0).center()
                                .child(text("P").font(ty.small).color(p.text)),
                            p,
                        )
                    })),
            )
            .child(row().size(22.0, 24.0).center().child(icon_close(10.5, p.text_muted))),
        NotchMode::Captured => row()
            .w_full()
            .h_full()
            .px(12.0)
            .gap(12.0)
            .center_y()
            .child(thumb(66.0, 50.0))
            .child(
                col().grow(1.0).h_fit().items_center().justify_center().gap(7.0)
                    .child(
                        row().w_full().gap(7.0).center()
                            .child(text("Copied").font(ty.body_medium).color(p.text))
                            .child(text("840×520 · Chrome").font(ty.meta).color(p.text_muted)),
                    )
                    .child(
                        row().gap(6.0).center()
                            .child(style_primary_btn(
                                row().h(25.0).px(9.0).gap(5.0).center()
                                    .child(text("Note").font(ty.small).color(p.primary_text))
                                    .child(text("N").font(ty.small).color(p.primary_text.alpha(0.72))),
                                p,
                            ))
                            .child(style_tactile_btn(
                                row().h(25.0).px(9.0).gap(5.0).center()
                                    .child(text("To-Do").font(ty.small).color(p.text))
                                    .child(text("T").font(ty.small).color(p.text_muted)),
                                p,
                            ))
                            .child(style_tactile_btn(
                                row().h(25.0).px(9.0).gap(5.0).center()
                                    .child(text("Annotate").font(ty.small).color(p.text))
                                    .child(text("A").font(ty.small).color(p.text_muted)),
                                p,
                            ))
                            .children(ns.experimental_pin.then(|| {
                                style_tactile_btn(
                                    row().h(25.0).px(9.0).gap(5.0).center()
                                        .child(text("Pin").font(ty.small).color(p.text))
                                        .child(text("P").font(ty.small).color(p.text_muted)),
                                    p,
                                )
                            })),
                    ),
            )
            .child(
                row().size(24.0, 24.0).center()
                    .child(icon_close(10.5, p.text_muted)),
            ),
        NotchMode::NoteComposer => col()
            .w_full()
            .h_full()
            .justify_between()
            .child(
                row().w_full().px(14.0).pt(14.0).gap(12.0).center_y()
                    .child(thumb(64.0, 46.0))
                    .child(
                        row().grow(1.0).shrink().min_w(0.0).h(36.0).px(11.0).center_y()
                            .radius(R_CARD - 1.0).continuous_corners()
                            .fill(p.well).border(1.0, p.border_strong).box_shadow(inset_recess(p))
                            .child(text(&ns.note_input.text).font(ty.body).color(p.text).truncate()),
                    ),
            )
            .child(
                col().w_full().child(h_seam(p)).child(
                    row().w_full().px(14.0).py(9.0).center_y().gap(8.0)
                        .child(spacer())
                        .child(
                            row().h(26.0).px(10.0).center().radius(R_CTRL)
                                .child(text("Cancel").font(ty.label).color(p.text_secondary)),
                        )
                        .child(style_primary_btn(
                            row().h(26.0).px(13.0).center()
                                .child(text("Save").font(ty.label).color(p.primary_text)),
                            p,
                        )),
                ),
            ),
        NotchMode::Toast { message, .. } => row()
            .w_full()
            .h_full()
            .px(14.0)
            .center()
            .child(text(message.clone()).font(ty.body_medium).color(p.text).truncate()),
    };

    let card = el()
        .size(w, h)
        .radius(R_FRAME)
        .continuous_corners()
        .box_shadow(chassis_shadow_contact(p))
        .box_shadow(chassis_shadow_ambient(p))
        .system_material(SystemMaterial::Popover)
        .child(
            el().w_full()
                .h_full()
                .radius(R_FRAME)
                .continuous_corners()
                .clip_rounded(R_FRAME)
                .fill(p.panel_translucent)
                .gradient(p.panel_top.alpha(0.96), p.panel_bot.alpha(0.96))
                .border_gradient(1.0, p.border_top, p.border_bot)
                .box_shadow(inset_top_light(p))
                .child(inner),
        );
    let outer = col().w_full().grow(1.0).items_center();
    match ns.position {
        HudPosition::Top => outer.pt(48.0).child(card),
        HudPosition::Bottom | HudPosition::Notch => outer.justify_end().pb(28.0).child(card),
    }
}

fn setup_capture_scene(s: &mut InboxState, finish: HudFinish) {
    let mut cs = CaptureOverlayState::new(finish, (0.0, 0.0), (720.0, 500.0), 2.0, s.handles.clone());
    let demo = synthetic_demo_screen(1440, 1000);
    let px = Pixels::new();
    px.set(demo.width, demo.height, demo.data);
    cs.preview_pixels = Some(px);
    cs.selection = Some([110.0, 92.0, 460.0, 276.0]);
    s.preview = PreviewScene::CaptureOverlay;
    s.preview_capture = Some(cs);
}

fn render_capture_preview(cs: &CaptureOverlayState) -> El {
    let p = ThemePreset::Charcoal.palette();
    let [sx, sy, sw, sh] = cs.selection.unwrap_or([120.0, 96.0, 440.0, 270.0]);
    let scrim = Color::BLACK.alpha(0.38);
    let mut root = el().w_full().h_full();
    if let Some(px) = &cs.preview_pixels {
        root = root.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .pixels_fit(px, SurfaceFit::Fill),
        );
    }
    root.child(el().pin(Some(0.0), Some(0.0), Some(0.0), None).h(sy).fill(scrim))
        .child(el().pin(Some(0.0), Some(sy + sh), Some(0.0), Some(0.0)).fill(scrim))
        .child(el().absolute(0.0, sy).size(sx, sh).fill(scrim))
        .child(el().pin(Some(sx + sw), Some(sy), Some(0.0), None).h(sh).fill(scrim))
        .child(el().absolute(sx, sy).size(sw, sh).border(1.5, Color::WHITE.alpha(0.90)))
        .child(
            row().absolute(sx, sy - 28.0).h(22.0).px(8.0).center_y().radius(R_CTRL)
                .fill(p.panel_translucent).border(1.0, p.border_strong)
                .child(text("880 × 540").font(font_mono_default()).color(p.text)),
        )
        .child(
            col()
                .pin(Some(0.0), None, Some(0.0), Some(28.0))
                .items_center()
                .child(capture_hint_pill(
                    cs.finish,
                    &cs.pointer,
                    cs.display_logical_size,
                    false,
                )),
        )
}

fn render_pin_preview(pin: &PinOverlayState) -> El {
    let p = pin.theme.palette();
    el().w_full()
        .h_full()
        .fill(p.bg_bot)
        .gradient(p.bg_top, p.bg_bot)
        .child(grain_overlay(p))
        .child(
            col()
                .w_full()
                .h_full()
                .center()
                .child(pin_card_content(pin, false)),
        )
}
