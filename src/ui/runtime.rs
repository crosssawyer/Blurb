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
use crate::storage::load_store;
use crate::ui::actions::{
    InboxState, SharedHandles, handle_record_bind_key, hud_placement, open_inbox, open_settings,
    register_all_global_shortcuts, save_annotations_and_copy, toggle_hud_position, toggle_theme,
    trigger_screen_capture,
};
use crate::ui::annotate::annotate_view;
use crate::ui::capture_overlay::{CaptureOverlayState, capture_on_key, capture_overlay_view};
use crate::ui::drawer::drawer_view;
use crate::ui::notch::{NOTCH_CANVAS, NotchState, notch_on_key, notch_view};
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
                    return true;
                }
                Key::Text(t) if t == "2" => {
                    ann.tool = ToolKind::Rect;
                    return true;
                }
                Key::Text(t) if t == "3" => {
                    ann.tool = ToolKind::Blur;
                    return true;
                }
                Key::Text(t) if t == "4" => {
                    ann.tool = ToolKind::Highlight;
                    return true;
                }
                Key::Command('z') => {
                    ann.annotations.pop();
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
            s.show_settings = !s.show_settings;
            if s.show_settings {
                s.refresh_storage_stats_async();
            }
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
        Key::Escape if s.show_settings => {
            s.show_settings = false;
            true
        }
        Key::Escape => {
            tx.close_window();
            true
        }
        _ => false,
    }
}

/// Crisp SDF anti-aliased rounded viewfinder + aperture lens macOS menu bar icon (44×44 @2×).
fn tray_icon() -> TrayIcon {
    const SIZE: u32 = 44;
    let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
    let c = 22.0_f32;
    for y in 0..SIZE {
        let py = y as f32 + 0.5;
        for x in 0..SIZE {
            let px = x as f32 + 0.5;
            // Signed distance to a rounded rectangle centered at (22, 22), half-size (14, 12), radius 4.5
            let qx = (px - c).abs() - (14.0 - 4.5);
            let qy = (py - c).abs() - (12.0 - 4.5);
            let sdf_rect =
                (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - 4.5;
            // Outer stroke ring of thickness 2.8px around the rounded frame
            let frame_cov = (1.55 - sdf_rect.abs()).clamp(0.0, 1.0);

            // Inner aperture circle centered at (22, 22), radius 5.2, stroke 2.6px
            let dist_c = (px - c).hypot(py - c);
            let lens_cov = (1.45 - (dist_c - 5.2).abs()).clamp(0.0, 1.0);

            let cov = frame_cov.max(lens_cov);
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

    rune::run_windows_with(RunOptions { accessory: !headless }, move |displays| {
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

        // Single disk read on boot — shared between InboxState and NotchState.
        let initial_store = load_store();
        let initial_open = initial_store.open_count();
        let initial_pos = initial_store.hud_position;
        let initial_density = initial_store.hud_density;
        let initial_auto_hide = initial_store.auto_hide_secs;
        let initial_font = initial_store.font;
        let initial_theme = ThemePreset::from_str(&initial_store.theme);
        let initial_keybinds = initial_store.keybinds.clone();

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
            .keep_running();

        if !start_open {
            app = app.windowless();
        }

        let notch_handle = app.overlay(
            OverlaySpec::new("Blurb HUD", NOTCH_CANVAS, notch_view)
                .options(OverlayOptions {
                    display: DisplayTarget::Primary,
                    placement: Some(hud_placement(initial_pos)),
                    level: OverlayLevel::AboveOverlays,
                    input: OverlayInput::Regions,
                    keys: KeyPolicy::OnDemand,
                    exclude_from_capture: true,
                    prewarm: true,
                    ..Default::default()
                })
                .srgb_blend(true)
                .on_key(notch_on_key),
            NotchState::new(
                initial_open,
                initial_theme,
                initial_font,
                initial_pos,
                initial_density,
                initial_auto_hide,
                notch_geom,
                initial_keybinds.clone(),
                handles.clone(),
            ),
        );

        let capture_handle = app.overlay(
            OverlaySpec::new("Blurb Capture", primary_logical, capture_overlay_view)
                .options(OverlayOptions {
                    display: DisplayTarget::Primary,
                    placement: Some(OverlayPlacement::FullScreen),
                    level: OverlayLevel::AboveStatus,
                    input: OverlayInput::All,
                    keys: KeyPolicy::OnDemand,
                    exclude_from_capture: true,
                    prewarm: true,
                    ..Default::default()
                })
                .on_key(capture_on_key),
            CaptureOverlayState::new(primary_origin, primary_logical, primary_scale, handles.clone()),
        );

        let inbox_handle = app.handle();
        let _ = handles.set(SharedHandles {
            inbox: inbox_handle,
            notch: notch_handle,
            capture: capture_handle,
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
                let ids = register_all_global_shortcuts(&h.inbox, &initial_keybinds);
                h.inbox.update(move |st, _| {
                    st.shortcut_ids = ids;
                    st.refresh_thumbnails_async();
                    st.refresh_storage_stats_async();
                });
            }
            wire_ipc(handles.clone());
            wire_tray(handles.clone(), &initial_keybinds);
        }

        vec![WindowSpec::from_app("snapnote", app)]
    });
}
