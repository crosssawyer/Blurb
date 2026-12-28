//! Multi-surface Rune runtime bootstrap: Inbox window, prewarmed HUD & Capture
//! overlays, global shortcuts, menu bar tray, and live IPC wiring.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rune::{
    App, AppSpec, Cx, DisplayTarget, El, Key, KeyEvent, KeyPolicy, OverlayInput, OverlayLevel,
    OverlayOptions, OverlayPlacement, OverlaySpec, RunOptions, Titlebar, Tray, TrayEvent,
    TrayIcon, TrayItem, TraySpec, Tx, WindowSpec,
};

use crate::ipc::{IpcCommand, spawn_ipc_listener};
use crate::model::{BindSlot, Keybinds, NotchGeometry, ToolKind};
use crate::sound::{
    TactileCue, set_haptics_enabled, set_sound_enabled, set_sound_profile, set_sound_volume,
    trigger,
};
use crate::storage::load_store;
use crate::ui::actions::{
    InboxState, SharedHandles, handle_record_bind_key, hud_placement, open_inbox, open_settings,
    register_all_global_shortcuts, save_annotations_and_copy, toggle_hud_position, toggle_theme,
    trigger_screen_capture,
};
use crate::ui::annotate::annotate_view;
use crate::ui::capture_overlay::{CaptureOverlayState, capture_on_key, capture_overlay_view};
use crate::ui::drawer::drawer_view;
use crate::ui::materials::material_prewarm_shaders;
use crate::ui::notch::{NOTCH_CANVAS, NotchState, notch_on_key, notch_view};
use crate::ui::onboarding::onboarding_view;
use crate::ui::pin_overlay::{PinOverlayState, pin_on_key, pin_overlay_view};
use crate::ui::previews::{PREVIEW_SCENES, render_preview_if_active};
use crate::ui::settings::settings_view;
use crate::ui::theme::{FAMILIES, FONTS, ThemePreset};

fn inbox_view(s: &InboxState, cx: &mut Cx<InboxState>) -> El {
    if let Some(preview) = render_preview_if_active(s) {
        return preview;
    }
    let leading_inset = cx.chrome_insets().leading;
    if s.annotating.is_some() {
        annotate_view(s, leading_inset)
    } else if s.show_onboarding {
        onboarding_view(s, leading_inset)
    } else if s.show_settings {
        settings_view(s, leading_inset)
    } else {
        drawer_view(s, leading_inset)
    }
}

fn inbox_on_key(s: &mut InboxState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if handle_record_bind_key(s, ev, tx) {
        return true;
    }

    if let Some(ann) = &mut s.annotating {
        if !ann.note.focused {
            match &ev.key {
                Key::Text(t) if t == "1" => {
                    ann.tool = ToolKind::Arrow;
                    trigger(tx, TactileCue::Tick);
                    return true;
                }
                Key::Text(t) if t == "2" => {
                    ann.tool = ToolKind::Rect;
                    trigger(tx, TactileCue::Tick);
                    return true;
                }
                Key::Text(t) if t == "3" => {
                    ann.tool = ToolKind::Blur;
                    trigger(tx, TactileCue::Tick);
                    return true;
                }
                Key::Text(t) if t == "4" => {
                    ann.tool = ToolKind::Highlight;
                    trigger(tx, TactileCue::Tick);
                    return true;
                }
                Key::Command('z') => {
                    if ann.undo_last() {
                        trigger(tx, TactileCue::Tick);
                    }
                    return true;
                }
                Key::Command('\r') => {
                    save_annotations_and_copy(s, tx);
                    return true;
                }
                Key::Escape => {
                    s.annotating = None;
                    return true;
                }
                _ => {}
            }
        }
        return false;
    }

    match &ev.key {
        Key::Command(',') => {
            if s.show_settings {
                s.close_settings();
            } else {
                s.recording_bind = None;
                s.show_settings = true;
                s.refresh_storage_stats_async();
            }
            true
        }
        Key::Command('f') if s.show_settings => {
            s.recording_bind = None;
            s.settings_search.focused = true;
            true
        }
        Key::Text(t) if t == "/" && s.show_settings && !s.settings_search.focused => {
            s.recording_bind = None;
            s.settings_search.focused = true;
            true
        }
        Key::Command('w') => {
            tx.close_window();
            true
        }
        Key::Command('q') => {
            tx.quit();
            true
        }
        Key::Escape if s.show_onboarding => {
            s.complete_onboarding();
            true
        }
        Key::Escape if s.show_settings => {
            if !s.settings_search.text.is_empty() {
                s.settings_search.clear();
            } else {
                s.close_settings();
            }
            true
        }
        Key::Escape => {
            tx.close_window();
            true
        }
        _ => false,
    }
}

/// Exact signed distance to a rounded rectangle centered at `(cx, cy)` with half-size `(hx, hy)` and corner radius `r`.
fn sdf_rounded_box(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - r);
    let qy = (py - cy).abs() - (hy - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Exact signed distance to a 2D triangle `(a, b, c)` (negative inside, positive outside).
fn sdf_triangle(p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    let e0 = (b.0 - a.0, b.1 - a.1);
    let e1 = (c.0 - b.0, c.1 - b.1);
    let e2 = (a.0 - c.0, a.1 - c.1);

    let v0 = (p.0 - a.0, p.1 - a.1);
    let v1 = (p.0 - b.0, p.1 - b.1);
    let v2 = (p.0 - c.0, p.1 - c.1);

    let dot = |u: (f32, f32), v: (f32, f32)| u.0 * v.0 + u.1 * v.1;
    let pq0 = {
        let t = (dot(v0, e0) / dot(e0, e0)).clamp(0.0, 1.0);
        (v0.0 - e0.0 * t, v0.1 - e0.1 * t)
    };
    let pq1 = {
        let t = (dot(v1, e1) / dot(e1, e1)).clamp(0.0, 1.0);
        (v1.0 - e1.0 * t, v1.1 - e1.1 * t)
    };
    let pq2 = {
        let t = (dot(v2, e2) / dot(e2, e2)).clamp(0.0, 1.0);
        (v2.0 - e2.0 * t, v2.1 - e2.1 * t)
    };

    let s = (e0.0 * e2.1 - e0.1 * e2.0).signum();
    let d0 = (dot(pq0, pq0), s * (v0.0 * e0.1 - v0.1 * e0.0));
    let d1 = (dot(pq1, pq1), s * (v1.0 * e1.1 - v1.1 * e1.0));
    let d2 = (dot(pq2, pq2), s * (v2.0 * e2.1 - v2.1 * e2.0));

    let min_d2 = d0.0.min(d1.0).min(d2.0);
    let min_side = d0.1.min(d1.1).min(d2.1);
    -min_d2.sqrt() * min_side.signum()
}

/// Crisp SDF anti-aliased Option A ("Drop Blurb") macOS menu bar template icon (44×44 @2×):
/// top notch bar + outlined chat blurb dropping below it with internal dot + text bar.
fn tray_icon() -> TrayIcon {
    const SIZE: u32 = 44;
    let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
    let scale = 28.0 / SIZE as f32;
    let aa = scale;

    for y in 0..SIZE {
        // Flip y so `v` grows upward in the 28×28 glyph coordinate space
        let v = 28.0 - (y as f32 + 0.5) * scale;
        for x in 0..SIZE {
            let u = (x as f32 + 0.5) * scale;

            // 1. Top notch pill bar: x in [6, 22], v in [23.5, 26.1]
            let d_notch = sdf_rounded_box(u, v, 14.0, 24.8, 8.0, 1.3, 1.3);

            // 2. Outlined chat blurb + bottom-left tail (seamless union SDF)
            let d_body = sdf_rounded_box(u, v, 14.0, 13.0, 11.0, 7.0, 4.0);
            let d_tail = sdf_triangle((u, v), (8.9, 6.8), (8.4, 2.2), (13.6, 6.8));
            let d_blurb_stroke = d_body.min(d_tail).abs() - 1.2;

            // 3. Internal accent dot + machined text dash
            let d_dot = (u - 10.2).hypot(v - 13.1) - 1.7;
            let d_dash = sdf_rounded_box(u, v, 17.1, 13.05, 3.1, 1.25, 1.25);

            let d = d_notch.min(d_blurb_stroke).min(d_dot).min(d_dash);
            let cov = ((0.5 * aa - d) / aa).clamp(0.0, 1.0);
            let alpha = (cov * 250.0).round() as u8;
            let idx = ((y * SIZE + x) * 4) as usize;
            pixels[idx..idx + 4].copy_from_slice(&[245, 245, 245, alpha]);
        }
    }
    TrayIcon::rgba(SIZE, SIZE, pixels).template(true)
}

fn tray_menu(kb: &Keybinds) -> Vec<TrayItem> {
    vec![
        TrayItem::action("snap", format!("Capture Screen ({})", kb.display(BindSlot::Capture))),
        TrayItem::action("note", format!("Quick Note ({})", kb.display(BindSlot::QuickNote))),
        TrayItem::action("inbox", format!("Open Blurb ({})", kb.display(BindSlot::ToggleInbox))),
        TrayItem::action("settings", "Settings (⌘,)"),
        TrayItem::Separator,
        TrayItem::action("hud-pos", "Cycle Preview Position (Bottom / Top / Notch)"),
        TrayItem::action("theme", "Cycle Theme (Charcoal / Stone / Matte Clay)"),
        TrayItem::Separator,
        TrayItem::action("quit", "Quit Blurb"),
    ]
}

fn wire_ipc(handles: Arc<OnceLock<SharedHandles>>) {
    spawn_ipc_listener(move |cmd| match cmd {
        IpcCommand::Reload => {
            if let Some(h) = handles.get() {
                h.inbox.update(|st, _| st.reload_from_disk());
            }
        }
        IpcCommand::Notify(msg) => {
            if let Some(h) = handles.get() {
                h.inbox.update(|st, _| st.reload_from_disk());
                h.notch.update(move |n, _| n.show_toast(msg, true, 3.5));
                h.notch.fade_in(Duration::from_millis(160));
            }
        }
        IpcCommand::Snap => trigger_screen_capture(&handles),
        IpcCommand::QuickNote => {
            if let Some(h) = handles.get() {
                h.notch.update(|n, _| n.enter_note_composer(false));
                h.notch.fade_in(Duration::from_millis(160));
            }
        }
        IpcCommand::OpenInbox => open_inbox(&handles),
    });
}

fn wire_tray(handles: Arc<OnceLock<SharedHandles>>, kb: &Keybinds) {
    let tooltip = format!(
        "Blurb — {} Capture · {} Note · {} Inbox",
        kb.display(BindSlot::Capture),
        kb.display(BindSlot::QuickNote),
        kb.display(BindSlot::ToggleInbox),
    );
    let spec = TraySpec::new("dev.blurb.app", "Blurb", tray_icon())
        .tooltip(tooltip)
        .menu(tray_menu(kb));
    if let Ok(tray) = Tray::new(spec, move |event| match event {
        TrayEvent::Activate { .. } => open_inbox(&handles),
        TrayEvent::Menu(id) => match id.as_str() {
            "snap" => trigger_screen_capture(&handles),
            "note" => {
                if let Some(h) = handles.get() {
                    h.notch.update(|n, _| n.enter_note_composer(false));
                    h.notch.fade_in(Duration::from_millis(160));
                }
            }
            "inbox" => open_inbox(&handles),
            "settings" => open_settings(&handles),
            "hud-pos" => {
                if let Some(h) = handles.get() {
                    h.inbox.update(|st, _| toggle_hud_position(st));
                }
            }
            "theme" => {
                if let Some(h) = handles.get() {
                    h.inbox.update(|st, _| toggle_theme(st));
                }
            }
            "quit" => {
                if let Some(h) = handles.get() {
                    h.inbox.quit();
                }
            }
            _ => {}
        },
        _ => {}
    }) {
        Box::leak(Box::new(tray));
    }
}

pub fn run_gui() {
    let headless = std::env::args().any(|a| {
        matches!(
            a.as_str(),
            "--snap"
                | "--tree"
                | "--script"
                | "--list-scenes"
                | "--list-windows"
                | "--trace"
                | "--strip"
                | "--video"
                | "--html"
                | "--desktop"
        )
    });
    let start_open = std::env::args().any(|a| a == "--open") || headless;
    let boot_store = if headless {
        crate::model::StoreData::default()
    } else {
        load_store()
    };
    let accessory = !headless && !boot_store.show_in_dock;

    rune::run_windows_with(RunOptions { accessory }, move |displays| {
        let handles = Arc::new(OnceLock::<SharedHandles>::new());
        let (primary_origin, primary_logical, primary_scale, notch_geom) = displays
            .iter()
            .find(|d| d.primary)
            .or_else(|| displays.first())
            .map(|d| {
                let scale = (d.scale as f32).max(1.0);
                let geom = NotchGeometry::from_macos_areas(
                    d.safe_area()[0],
                    d.auxiliary_top_left_area(),
                    d.auxiliary_top_right_area(),
                );
                (
                    (d.position.0 as f32 / scale, d.position.1 as f32 / scale),
                    (d.size.0 as f32 / scale, d.size.1 as f32 / scale),
                    scale,
                    geom,
                )
            })
            .unwrap_or(((0.0, 0.0), (1440.0, 900.0), 2.0, NotchGeometry::default()));

        // Single disk read on boot — shared between InboxState, NotchState, and PinOverlayState.
        let initial_store = boot_store;
        set_haptics_enabled(initial_store.haptics_enabled);
        set_sound_enabled(initial_store.sound_enabled);
        set_sound_volume(initial_store.sound_volume);
        set_sound_profile(initial_store.sound_profile);
        let start_open = start_open || !initial_store.onboarding_done;
        let initial_open = initial_store.open_count();
        let initial_pos = initial_store.hud_position;
        let initial_density = initial_store.hud_density;
        let initial_finish = initial_store.hud_finish;
        let initial_auto_hide = initial_store.auto_hide_secs;
        let initial_font = initial_store.font;
        let initial_theme = ThemePreset::from_str(&initial_store.theme);
        let initial_keybinds = initial_store.keybinds.clone();
        let initial_exp_pin = initial_store.experimental_pin;
        let initial_pin_dock = initial_store.pin_dock;
        let initial_pin_style = initial_store.pin_style;

        let init_handles = handles.clone();
        let init_store = initial_store;
        let inbox_spec = AppSpec::<InboxState> {
            fonts: FONTS,
            families: FAMILIES,
            scenes: PREVIEW_SCENES,
            on_key: Some(inbox_on_key),
            ..AppSpec::new(
                "Blurb",
                (720.0, 540.0),
                || InboxState::from_store(Default::default(), Arc::new(OnceLock::new())),
                inbox_view,
            )
        };

        let mut app = App::new(inbox_spec)
            .init(move || InboxState::from_store(init_store, init_handles.clone()))
            .titlebar(Titlebar::new(46.0))
            .standard_menus()
            .on_reopen(|s, _has_visible, _| {
                s.annotating = None;
                s.close_settings();
                s.reload_from_disk();
                if let Some(h) = s.handles.get() {
                    h.inbox.open();
                    h.inbox.focus();
                }
                true
            })
            .prewarm_shaders(material_prewarm_shaders())
            .keep_running();

        if !start_open {
            app = app.windowless();
        }

        let notch_handle = app.overlay(
            OverlaySpec::new("Blurb HUD", NOTCH_CANVAS, notch_view)
                .options(OverlayOptions {
                    display: DisplayTarget::UnderPointer,
                    follow_pointer: true,
                    placement: Some(hud_placement(initial_pos)),
                    level: OverlayLevel::AboveOverlays,
                    input: OverlayInput::Regions,
                    keys: KeyPolicy::OnDemand,
                    exclude_from_capture: true,
                    prewarm: true,
                    ..Default::default()
                })
                .animate_reveal()
                .srgb_blend(true)
                .on_key(notch_on_key),
            NotchState::new(
                initial_open,
                initial_theme,
                initial_font,
                initial_pos,
                initial_density,
                initial_finish,
                initial_auto_hide,
                notch_geom,
                initial_keybinds.clone(),
                initial_exp_pin,
                handles.clone(),
            ),
        );

        let capture_handle = app.overlay(
            OverlaySpec::new("Blurb Capture", primary_logical, capture_overlay_view)
                .options(OverlayOptions {
                    display: DisplayTarget::UnderPointer,
                    follow_pointer: true,
                    placement: Some(OverlayPlacement::FullScreen),
                    level: OverlayLevel::AboveStatus,
                    input: OverlayInput::All,
                    keys: KeyPolicy::OnDemand,
                    exclude_from_capture: true,
                    prewarm: true,
                    ..Default::default()
                })
                .animate_reveal()
                .srgb_blend(true)
                .on_key(capture_on_key),
            CaptureOverlayState::new(
                initial_finish,
                primary_origin,
                primary_logical,
                primary_scale,
                handles.clone(),
            ),
        );

        let pin_handle = app.overlay(
            OverlaySpec::new("Blurb Pin", (312.0, 206.0), pin_overlay_view)
                .options(OverlayOptions {
                    display: DisplayTarget::UnderPointer,
                    follow_pointer: true,
                    placement: Some(PinOverlayState::docked_placement(initial_pin_dock)),
                    level: OverlayLevel::AboveStatus,
                    input: OverlayInput::Regions,
                    keys: KeyPolicy::OnDemand,
                    exclude_from_capture: true,
                    prewarm: true,
                    ..Default::default()
                })
                .animate_reveal()
                .srgb_blend(true)
                .on_key(pin_on_key),
            PinOverlayState::new(
                initial_theme,
                initial_font,
                initial_pin_dock,
                initial_pin_style,
                initial_auto_hide,
                handles.clone(),
            ),
        );

        let inbox_handle = app.handle();
        let _ = handles.set(SharedHandles {
            inbox: inbox_handle,
            notch: notch_handle,
            capture: capture_handle,
            pin: pin_handle,
            primary_logical,
        });

        if !headless {
            eprintln!(
                "Blurb ready [{} · HUD:{}] · {} Snap · {} Quick Note · {} Inbox",
                initial_theme.label(),
                initial_pos.label(),
                initial_keybinds.display(BindSlot::Capture),
                initial_keybinds.display(BindSlot::QuickNote),
                initial_keybinds.display(BindSlot::ToggleInbox),
            );
            if let Some(h) = handles.get() {
                let kb = initial_keybinds.clone();
                let boot_handles = handles.clone();
                // Register global shortcuts inside `inbox.update` so execution runs strictly
                // AFTER Rune's event loop attaches `ShortcutsGuard` (calling `register_shortcut`
                // before the loop starts returns `ShortcutError::NotRunning`).
                h.inbox.update(move |st, _| {
                    if let Some(h) = boot_handles.get() {
                        st.shortcut_ids = register_all_global_shortcuts(&h.inbox, &kb);
                    }
                    st.refresh_thumbnails_async();
                    st.refresh_storage_stats_async();
                    st.check_updates_async(false);
                });
            }
            wire_ipc(handles.clone());
            wire_tray(handles.clone(), &initial_keybinds);
        }

        vec![WindowSpec::from_app("blurb", app)]
    });
}
