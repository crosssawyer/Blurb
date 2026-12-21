//! Multi-surface Rune runtime wiring for SnapNote (lock-free `OnceLock<SharedHandles>`).

pub mod annotate;
pub mod capture_overlay;
pub mod drawer;
pub mod notch;
pub mod settings;
pub mod theme;

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rune::{
    Align, App, AppHandle, AppSpec, ClipboardContent, ClipboardImage, Cx, DisplayTarget, El, Key,
    KeyEvent, KeyPolicy, OverlayHandle, OverlayInput, OverlayLevel, OverlayOptions, OverlayPlacement,
    OverlaySpec, Pixels, RunOptions, ScreenEdge, TextEdit, Titlebar, Tray, TrayEvent, TrayIcon,
    TrayItem, TraySpec, Tx, WindowSpec,
};

use crate::capture::{
    RgbaBuffer, capture_region_to_png, copy_png_file_to_clipboard_macos, frontmost_app_name,
    png_dimensions, synthetic_demo_screen,
};
use crate::store::{
    Annotation, CaptureItem, FontPreset, HudDensity, HudPosition, IpcCommand, StoreData, ToolKind,
    alloc_media_paths, delete_item_files, ensure_dirs, load_store, save_store, spawn_ipc_listener,
};
use crate::ui::annotate::{AnnotateSession, annotate_view};
use crate::ui::capture_overlay::{
    CaptureOverlayState, capture_on_key, capture_overlay_view,
};
use crate::ui::drawer::{FilterTab, drawer_view};
use crate::ui::notch::{
    NOTCH_CANVAS, NotchMode, NotchState, notch_dimensions, notch_on_key, notch_poll,
    notch_scene_backdrop, notch_view,
};
use crate::ui::settings::{SettingsTab, settings_view};
use crate::ui::theme::{FAMILIES, FONTS, ThemePreset};

/// Lock-free shared handles set once at startup — eliminates any possibility of re-entrant deadlocks.
pub struct SharedHandles {
    pub inbox: AppHandle<InboxState>,
    pub notch: OverlayHandle<NotchState>,
    pub capture: OverlayHandle<CaptureOverlayState>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewScene {
    None,
    NotchIdle,
    NotchHover,
    NotchCaptured,
    NotchNote,
    NotchAgent,
    CaptureOverlay,
}

pub struct InboxState {
    pub theme: ThemePreset,
    pub hud_position: HudPosition,
    pub show_settings: bool,
    pub settings_tab: SettingsTab,
    pub store: StoreData,
    pub filter: FilterTab,
    pub quick_add: TextEdit,
    pub thumbs: HashMap<u64, Pixels>,
    pub annotating: Option<AnnotateSession>,
    pub banner: Option<String>,
    pub handles: Arc<OnceLock<SharedHandles>>,
    pub preview: PreviewScene,
    pub preview_notch: Option<NotchState>,
    pub preview_capture: Option<CaptureOverlayState>,
}

impl InboxState {
    pub fn new(handles: Arc<OnceLock<SharedHandles>>) -> Self {
        let store = load_store();
        let theme = ThemePreset::from_str(&store.theme);
        let hud_position = store.hud_position;
        let mut s = Self {
            theme,
            hud_position,
            show_settings: false,
            settings_tab: SettingsTab::General,
            store,
            filter: FilterTab::Open,
            quick_add: TextEdit::new(""),
            thumbs: HashMap::new(),
            annotating: None,
            banner: None,
            handles,
            preview: PreviewScene::None,
            preview_notch: None,
            preview_capture: None,
        };
        s.refresh_thumbnails();
        s
    }

    pub fn reload_from_disk(&mut self) {
        self.store = load_store();
        self.hud_position = self.store.hud_position;
        self.theme = ThemePreset::from_str(&self.store.theme);
        self.refresh_thumbnails();
        sync_notch_open_count(&self.handles, self.store.open_count());
    }

    pub fn refresh_thumbnails(&mut self) {
        for item in &self.store.items {
            if let Some(path) = &item.image_path
                && !self.thumbs.contains_key(&item.id)
                && let Ok(buf) = RgbaBuffer::from_png_file(Path::new(path))
            {
                let thumb = buf.thumbnail(160, 112);
                let px = Pixels::new();
                px.set(thumb.width, thumb.height, thumb.data);
                self.thumbs.insert(item.id, px);
            }
        }
    }
}

fn hud_placement(pos: HudPosition) -> OverlayPlacement {
    match pos {
        HudPosition::Bottom => OverlayPlacement::Edge {
            edge: ScreenEdge::Bottom,
            margin: 26.0,
            align: Align::Center,
            inset: 0.0,
        },
        HudPosition::TopNotch => OverlayPlacement::Edge {
            edge: ScreenEdge::Top,
            margin: 42.0,
            align: Align::Center,
            inset: 0.0,
        },
    }
}

pub fn set_theme(s: &mut InboxState, next: ThemePreset) {
    s.theme = next;
    s.store.theme = next.as_str().to_owned();
    let _ = save_store(&s.store);
    s.banner = Some(format!("Theme changed to {}", next.label()));
    if let Some(h) = s.handles.get() {
        h.notch.update(move |n, _| n.theme = next);
    }
}

pub fn toggle_theme(s: &mut InboxState) {
    set_theme(s, s.theme.next());
}

pub fn set_font(s: &mut InboxState, next: FontPreset) {
    s.store.font = next;
    let _ = save_store(&s.store);
    s.banner = Some(format!("Font changed to {}", next.label()));
    if let Some(h) = s.handles.get() {
        h.notch.update(move |n, _| n.font = next);
    }
}

pub fn set_hud_position(s: &mut InboxState, next: HudPosition) {
    s.hud_position = next;
    s.store.hud_position = next;
    let _ = save_store(&s.store);
    let label = match next {
        HudPosition::Bottom => "Bottom",
        HudPosition::TopNotch => "Top",
    };
    s.banner = Some(format!("HUD position set to {label}"));
    if let Some(h) = s.handles.get() {
        h.notch.set_placement(Some(hud_placement(next)));
        h.notch.update(move |n, _| {
            n.position = next;
            n.show_toast(format!("HUD moved to {label}"), false, 1.6);
        });
        h.notch.fade_in(Duration::from_millis(140));
    }
}

pub fn toggle_hud_position(s: &mut InboxState) {
    set_hud_position(s, s.hud_position.toggle());
}

pub fn set_hud_density(s: &mut InboxState, next: HudDensity) {
    s.store.hud_density = next;
    let _ = save_store(&s.store);
    s.banner = Some(format!("Post-capture HUD set to {}", next.label()));
    if let Some(h) = s.handles.get() {
        h.notch.update(move |n, _| n.density = next);
    }
}

pub fn set_auto_hide_secs(s: &mut InboxState, secs: u64) {
    s.store.auto_hide_secs = secs;
    let _ = save_store(&s.store);
    s.banner = Some(if secs == 0 {
        "Post-capture HUD stays until dismissed".into()
    } else {
        format!("Auto-hide set to {secs}s")
    });
    if let Some(h) = s.handles.get() {
        h.notch.update(move |n, _| n.auto_hide_secs = secs);
    }
}

pub fn set_retention_days(s: &mut InboxState, days: u64) {
    s.store.retention_days = days;
    let pruned = s.store.prune_expired();
    let _ = save_store(&s.store);
    sync_notch_open_count(&s.handles, s.store.open_count());
    s.banner = Some(if days == 0 {
        "Auto-delete disabled — keeping captures forever".into()
    } else if pruned > 0 {
        format!("Auto-delete set to {days} days · removed {pruned} expired")
    } else {
        format!("Auto-delete set to {days} days")
    });
}

pub fn toggle_auto_copy(s: &mut InboxState) {
    s.store.auto_copy = !s.store.auto_copy;
    let _ = save_store(&s.store);
    s.banner = Some(if s.store.auto_copy {
        "Automatic clipboard copy enabled".into()
    } else {
        "Automatic clipboard copy disabled".into()
    });
}

pub fn copy_mcp_config(s: &mut InboxState, tx: &mut Tx) {
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "snapnote".into());
    let snippet = format!(
        "{{\n  \"mcpServers\": {{\n    \"blurb\": {{\n      \"command\": \"{exe}\",\n      \"args\": [\"mcp\"]\n    }}\n  }}\n}}"
    );
    tx.copy_rich(ClipboardContent::new(snippet));
    s.banner = Some("Copied MCP config to clipboard".into());
}

pub fn clear_completed_items(s: &mut InboxState) {
    let before = s.store.items.len();
    let mut done_ids = Vec::new();
    for item in &s.store.items {
        if item.is_todo && item.done {
            done_ids.push(item.id);
            delete_item_files(item);
        }
    }
    s.store.items.retain(|i| !(i.is_todo && i.done));
    for id in done_ids {
        s.thumbs.remove(&id);
    }
    let removed = before.saturating_sub(s.store.items.len());
    let _ = save_store(&s.store);
    sync_notch_open_count(&s.handles, s.store.open_count());
    s.banner = Some(format!("Cleared {removed} completed items"));
}

fn sync_notch_open_count(handles: &Arc<OnceLock<SharedHandles>>, open_count: usize) {
    if let Some(h) = handles.get() {
        h.notch.update(move |n, _| n.open_todos = open_count);
    }
}

/// Instant (<10ms) screen capture trigger: opens the prewarmed transparent GPU reticle immediately.
pub fn trigger_screen_capture(handles: &Arc<OnceLock<SharedHandles>>) {
    if let Some(h) = handles.get() {
        h.notch.hide();
        h.capture.update(|s, _| s.reset_for_live_capture());
        h.capture.show();
        h.capture.request_keys();
    }
    let handles_bg = handles.clone();
    std::thread::spawn(move || {
        if let Some(app_name) = frontmost_app_name()
            && let Some(h) = handles_bg.get()
        {
            h.capture.update(move |s, _| s.source_app = Some(app_name));
        }
    });
}

/// Fast region capture on pointer release: hides overlay immediately, captures ONLY the
/// selected screen rectangle via `screencapture -x -R...` off-thread, copies directly to
/// clipboard, and reveals the bottom-center (or notch) HUD.
pub fn finish_region_capture(s: &mut CaptureOverlayState, rect: [f32; 4]) {
    let rx = (s.display_origin.0 + rect[0]).round() as i32;
    let ry = (s.display_origin.1 + rect[1]).round() as i32;
    let rw = rect[2].round().max(1.0) as u32;
    let rh = rect[3].round().max(1.0) as u32;
    let source_app = s.source_app.clone();
    let handles = s.handles.clone();

    s.selection = None;
    if let Some(h) = handles.get() {
        h.capture.hide();
    }

    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(24));

        let _ = ensure_dirs();
        let mut store = load_store();
        let auto_copy = store.auto_copy;
        let auto_hide = store.auto_hide_secs as f64;
        let id = store.next_id.max(1);
        let (raw_path, exported_path) = alloc_media_paths(id);

        let png_bytes = match capture_region_to_png(rx, ry, rw, rh, &exported_path) {
            Ok(bytes) => bytes,
            Err(err) => {
                eprintln!("snapnote capture error: {err}");
                if let Some(h) = handles.get() {
                    h.notch.update(move |n, _| n.show_toast(err, true, 4.0));
                    h.notch.fade_in(Duration::from_millis(140));
                }
                return;
            }
        };

        if auto_copy {
            let clip_path = exported_path.clone();
            std::thread::spawn(move || {
                let _ = copy_png_file_to_clipboard_macos(&clip_path);
            });
        }

        let raw_copy_dst = raw_path.clone();
        let raw_copy_bytes = png_bytes.clone();
        std::thread::spawn(move || {
            let _ = fs::write(&raw_copy_dst, &raw_copy_bytes);
        });

        let (px_w, px_h) = png_dimensions(&png_bytes).unwrap_or((rw, rh));
        let item = store.add_item(
            String::new(),
            Vec::new(),
            source_app.clone(),
            Some(exported_path.to_string_lossy().into_owned()),
            Some(raw_path.to_string_lossy().into_owned()),
            (px_w, px_h),
            false,
        );
        let open_count = store.open_count();
        let _ = save_store(&store);

        let thumb_px = RgbaBuffer::from_png_bytes(&png_bytes).ok().map(|buf| {
            let thumb = buf.thumbnail(160, 112);
            let px = Pixels::new();
            px.set(thumb.width, thumb.height, thumb.data);
            px
        });

        let clip_img = if auto_copy {
            ClipboardImage::from_png(png_bytes)
        } else {
            None
        };

        if let Some(h) = handles.get() {
            let item_id = item.id;
            let inbox_thumb = thumb_px.clone();
            h.inbox.update(move |st, _| {
                st.store = load_store();
                if let Some(t) = inbox_thumb {
                    st.thumbs.insert(item_id, t);
                }
                st.banner = Some(if auto_copy {
                    format!("Captured {px_w}×{px_h} · Copied to clipboard")
                } else {
                    format!("Captured {px_w}×{px_h}")
                });
            });

            h.notch.update(move |n, tx| {
                if let Some(img) = clip_img {
                    tx.copy_rich(ClipboardContent::new("").with_image(img));
                }
                n.open_todos = open_count;
                n.auto_hide_secs = auto_hide as u64;
                n.last_capture_id = Some(item_id);
                n.last_capture_dims = (px_w, px_h);
                n.last_capture_app = source_app;
                n.last_thumb = thumb_px;
                n.mode = NotchMode::Captured;
                n.schedule_auto_hide(auto_hide);
            });
            h.notch.fade_in(Duration::from_millis(140));
            h.notch.request_keys();
        }
    });
}

pub fn save_note_from_notch(
    handles: &Arc<OnceLock<SharedHandles>>,
    attach_capture_id: Option<u64>,
    blurb: String,
) -> usize {
    let mut store = load_store();
    if let Some(id) = attach_capture_id
        && let Some(item) = store.items.iter_mut().find(|i| i.id == id)
    {
        item.blurb = blurb.clone();
        item.is_todo = true;
        item.done = false;
        for t in crate::store::extract_hashtags(&blurb) {
            if !item.tags.contains(&t) {
                item.tags.push(t);
            }
        }
    } else {
        store.add_item(blurb, Vec::new(), Some("HUD".into()), None, None, (0, 0), true);
    }
    let open = store.open_count();
    let _ = save_store(&store);
    if let Some(h) = handles.get() {
        h.inbox.update(|st, _| st.reload_from_disk());
    }
    open
}

pub fn promote_capture_to_todo(handles: &Arc<OnceLock<SharedHandles>>, id: u64) -> usize {
    let mut store = load_store();
    if let Some(item) = store.items.iter_mut().find(|i| i.id == id) {
        item.is_todo = true;
        item.done = false;
    }
    let open = store.open_count();
    let _ = save_store(&store);
    if let Some(h) = handles.get() {
        h.inbox.update(move |st, _| {
            st.reload_from_disk();
            st.banner = Some("Added capture to To-Dos".into());
        });
    }
    open
}

pub fn promote_item_in_inbox(s: &mut InboxState, id: u64) {
    if let Some(item) = s.store.items.iter_mut().find(|i| i.id == id) {
        item.is_todo = true;
        item.done = false;
    }
    let _ = save_store(&s.store);
    sync_notch_open_count(&s.handles, s.store.open_count());
    s.banner = Some("Added capture to To-Dos".into());
}

pub fn open_inbox(handles: &Arc<OnceLock<SharedHandles>>) {
    if let Some(h) = handles.get() {
        h.inbox.update(|st, _| {
            st.annotating = None;
            st.show_settings = false;
            st.reload_from_disk();
        });
        h.inbox.open();
        h.inbox.focus();
    }
}

pub fn open_settings(handles: &Arc<OnceLock<SharedHandles>>) {
    if let Some(h) = handles.get() {
        h.inbox.update(|st, _| {
            st.annotating = None;
            st.show_settings = true;
            st.reload_from_disk();
        });
        h.inbox.open();
        h.inbox.focus();
    }
}

pub fn open_annotate_for_id(handles: &Arc<OnceLock<SharedHandles>>, id: u64) {
    if let Some(h) = handles.get() {
        h.inbox.update(move |st, _| {
            st.show_settings = false;
            st.reload_from_disk();
            begin_annotate_in_inbox(st, id);
        });
        h.inbox.open();
        h.inbox.focus();
    }
}

pub fn begin_annotate_in_inbox(s: &mut InboxState, id: u64) {
    let Some(item) = s.store.items.iter().find(|i| i.id == id).cloned() else {
        return;
    };
    let path = item
        .raw_image_path
        .as_deref()
        .or(item.image_path.as_deref())
        .unwrap_or("");
    let buf = if !path.is_empty() {
        RgbaBuffer::from_png_file(Path::new(path)).ok()
    } else {
        None
    };
    let buf = buf.unwrap_or_else(|| synthetic_demo_screen(960, 600));
    let px = Pixels::new();
    px.set(buf.width, buf.height, buf.data.clone());

    let max_w = 660.0_f32;
    let max_h = 360.0_f32;
    let scale = (max_w / buf.width.max(1) as f32)
        .min(max_h / buf.height.max(1) as f32)
        .min(1.0);
    let stage_size = (
        (buf.width as f32 * scale).round().max(180.0),
        (buf.height as f32 * scale).round().max(120.0),
    );

    s.show_settings = false;
    s.annotating = Some(AnnotateSession {
        item_id: item.id,
        tool: ToolKind::Arrow,
        annotations: item.annotations.clone(),
        active_drag: None,
        preview_pixels: px,
        note: TextEdit::new(&item.blurb),
        add_to_todo: item.is_todo,
        stage_size,
    });
}

pub fn save_annotations_and_copy(s: &mut InboxState, tx: &mut Tx) {
    let Some(ann) = s.annotating.take() else {
        return;
    };
    let Some(item) = s.store.items.iter_mut().find(|i| i.id == ann.item_id) else {
        return;
    };
    item.blurb = ann.note.text.trim().to_owned();
    if ann.add_to_todo || !item.blurb.is_empty() {
        item.is_todo = true;
    } else {
        item.is_todo = false;
    }
    item.annotations = ann.annotations.clone();
    for t in crate::store::extract_hashtags(&item.blurb) {
        if !item.tags.contains(&t) {
            item.tags.push(t);
        }
    }

    let raw_src = item
        .raw_image_path
        .clone()
        .or_else(|| item.image_path.clone());
    let export_dst = item.image_path.clone();

    if let (Some(src), Some(dst)) = (raw_src, export_dst)
        && let Ok(raw_buf) = RgbaBuffer::from_png_file(Path::new(&src))
    {
        let baked = raw_buf.with_annotations(&item.annotations);
        if let Ok(png) = baked.encode_png() {
            let _ = fs::write(&dst, &png);
            if let Some(clip_img) = ClipboardImage::from_png(png) {
                tx.copy_rich(ClipboardContent::new("").with_image(clip_img));
            }
            let dst_clone = dst.clone();
            std::thread::spawn(move || {
                let _ = copy_png_file_to_clipboard_macos(Path::new(&dst_clone));
            });
            let thumb = baked.thumbnail(160, 112);
            let px = Pixels::new();
            px.set(thumb.width, thumb.height, thumb.data);
            s.thumbs.insert(item.id, px);
        }
    }

    let _ = save_store(&s.store);
    sync_notch_open_count(&s.handles, s.store.open_count());
    s.banner = Some("Saved and copied to clipboard".into());
    if let Some(h) = s.handles.get() {
        h.notch.update(|n, _| n.show_toast("Saved and copied", false, 1.8));
        h.notch.fade_in(Duration::from_millis(140));
    }
}

pub fn toggle_item_done(s: &mut InboxState, id: u64) {
    if let Some(item) = s.store.items.iter_mut().find(|i| i.id == id) {
        item.done = !item.done;
    }
    let _ = save_store(&s.store);
    sync_notch_open_count(&s.handles, s.store.open_count());
}

pub fn delete_item(s: &mut InboxState, id: u64) {
    if let Some(item) = s.store.items.iter().find(|i| i.id == id) {
        delete_item_files(item);
    }
    s.store.items.retain(|i| i.id != id);
    s.thumbs.remove(&id);
    let _ = save_store(&s.store);
    sync_notch_open_count(&s.handles, s.store.open_count());
}

pub fn copy_item_image(s: &mut InboxState, id: u64, tx: &mut Tx) {
    let Some(path) = s
        .store
        .items
        .iter()
        .find(|i| i.id == id)
        .and_then(|i| i.image_path.clone())
    else {
        return;
    };
    if let Ok(bytes) = fs::read(&path)
        && let Some(img) = ClipboardImage::from_png(bytes)
    {
        tx.copy_rich(ClipboardContent::new("").with_image(img));
    }
    let path_clone = path.clone();
    std::thread::spawn(move || {
        let _ = copy_png_file_to_clipboard_macos(Path::new(&path_clone));
    });
    s.banner = Some("Copied to clipboard".into());
}

pub fn submit_inbox_quick_add(s: &mut InboxState) {
    let text = s.quick_add.text.trim().to_owned();
    if text.is_empty() {
        return;
    }
    s.store
        .add_item(text, Vec::new(), Some("Inbox".into()), None, None, (0, 0), true);
    s.quick_add.clear();
    let _ = save_store(&s.store);
    sync_notch_open_count(&s.handles, s.store.open_count());
}

fn inbox_view(s: &InboxState, cx: &mut Cx<InboxState>) -> El {
    let leading_inset = cx.chrome_insets().leading;
    match s.preview {
        PreviewScene::NotchIdle
        | PreviewScene::NotchHover
        | PreviewScene::NotchCaptured
        | PreviewScene::NotchNote
        | PreviewScene::NotchAgent => {
            if let Some(ns) = &s.preview_notch {
                let pill = render_notch_preview(ns);
                let caption = match s.preview {
                    PreviewScene::NotchIdle => "HUD // IDLE PRESENCE",
                    PreviewScene::NotchHover => "HUD // HOVER ACTION DECK",
                    PreviewScene::NotchCaptured => "HUD // COPIED TO CLIPBOARD (N TO ADD NOTE)",
                    PreviewScene::NotchNote => "HUD // INLINE NOTE COMPOSER",
                    PreviewScene::NotchAgent => "HUD // LIVE AGENT PULSE",
                    _ => "",
                };
                return notch_scene_backdrop(pill, caption, ns.theme, ns.position);
            }
        }
        PreviewScene::CaptureOverlay => {
            if let Some(cs) = &s.preview_capture {
                return render_capture_preview(cs);
            }
        }
        PreviewScene::None => {}
    }

    if s.annotating.is_some() {
        annotate_view(s, leading_inset)
    } else if s.show_settings {
        settings_view(s, leading_inset)
    } else {
        drawer_view(s, leading_inset)
    }
}

fn render_notch_preview(ns: &NotchState) -> El {
    use rune::{SurfaceFit, SystemMaterial, col, el, row, spacer, text};
    use crate::ui::theme::*;

    let p = ns.theme.palette();
    let ty = TypeScale::for_font(ns.font);
    let (w, h) = notch_dimensions(&ns.mode, ns.density);

    let thumb = |tw: f32, th: f32| {
        let base = el()
            .size(tw, th)
            .radius(5.0)
            .continuous_corners()
            .clip_rounded(5.0)
            .fill(p.well)
            .border(1.0, p.border);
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
                    )),
            )
            .child(text("×").font(ty.label).color(p.text_muted)),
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
                            )),
                    ),
            )
            .child(
                row().size(24.0, 24.0).center()
                    .child(text("×").font(ty.label).color(p.text_muted)),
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

    let outer = col().w_full().grow(1.0).items_center();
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
    match ns.position {
        HudPosition::Bottom => outer.justify_end().pb(28.0).child(card),
        HudPosition::TopNotch => outer.pt(32.0).child(card),
    }
}

fn render_capture_preview(cs: &CaptureOverlayState) -> El {
    use rune::{Color, SurfaceFit, col, el, row, text};
    use crate::ui::theme::*;

    let p = ThemePreset::Charcoal.palette();
    let [sx, sy, sw, sh] = cs.selection.unwrap_or([120.0, 96.0, 440.0, 270.0]);
    let scrim = Color::BLACK.alpha(0.38);
    let mut root = el().w_full().h_full();
    if let Some(px) = &cs.preview_pixels {
        root = root.child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).pixels_fit(px, SurfaceFit::Fill));
    }
    root
        .child(el().pin(Some(0.0), Some(0.0), Some(0.0), None).h(sy).fill(scrim))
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
            col().pin(Some(0.0), None, Some(0.0), Some(28.0)).items_center().child(
                row().h(30.0).px(12.0).center_y().radius(R_FRAME)
                    .fill(p.panel_translucent).border(1.0, p.border_strong)
                    .child(text("Drag to capture  ·  Esc to cancel").font(font_label_default()).color(p.text_secondary)),
            ),
        )
}

fn inbox_on_key(s: &mut InboxState, ev: &KeyEvent, tx: &mut Tx) -> bool {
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

fn populate_demo_data(s: &mut InboxState) {
    let demo = synthetic_demo_screen(960, 600);
    let thumb_buf = demo.thumbnail(160, 112);
    let thumb_px = Pixels::new();
    thumb_px.set(thumb_buf.width, thumb_buf.height, thumb_buf.data);

    let now = crate::store::unix_now();
    s.store = StoreData {
        next_id: 5,
        hud_position: HudPosition::Bottom,
        hud_density: HudDensity::Standard,
        theme: s.theme.as_str().to_owned(),
        font: FontPreset::GeistSf,
        auto_hide_secs: 5,
        auto_copy: true,
        retention_days: 7,
        items: vec![
            CaptureItem {
                id: 4,
                blurb: "Check PTC corridor telemetry spike near MP 142 before Thursday sync #rail #exec".into(),
                is_todo: true,
                done: false,
                tags: vec!["rail".into(), "exec".into()],
                created_unix: now.saturating_sub(180),
                source_app: Some("Herzog Rail Monitor".into()),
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
                blurb: "Send SpeedTrax demo clip to exec team #exec #rail".into(),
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
}

fn setup_notch_scene(
    s: &mut InboxState,
    scene: PreviewScene,
    mode: NotchMode,
    theme: ThemePreset,
    density: HudDensity,
) {
    let demo = synthetic_demo_screen(960, 600);
    let thumb = demo.thumbnail(160, 112);
    let px = Pixels::new();
    px.set(thumb.width, thumb.height, thumb.data);

    let mut ns = NotchState::new(
        3,
        theme,
        FontPreset::GeistSf,
        HudPosition::Bottom,
        density,
        5,
        s.handles.clone(),
    );
    ns.mode = mode;
    ns.last_capture_id = Some(4);
    ns.last_capture_dims = (840, 520);
    ns.last_capture_app = Some("Herzog Rail Monitor".into());
    ns.last_thumb = Some(px);
    ns.note_input = TextEdit::new("Follow up on PTC telemetry spike at MP 142 #rail #exec");
    s.theme = theme;
    s.preview = scene;
    s.preview_notch = Some(ns);
}

fn tray_icon() -> TrayIcon {
    const SIZE: u32 = 44;
    let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let in_outer = (8..36).contains(&x) && (8..36).contains(&y);
            let in_inner_hole = (11..33).contains(&x) && (11..33).contains(&y);
            let in_core = (18..26).contains(&x) && (18..26).contains(&y);
            let alpha = if (in_outer && !in_inner_hole) || in_core {
                245u8
            } else {
                0u8
            };
            let idx = ((y * SIZE + x) * 4) as usize;
            pixels[idx..idx + 4].copy_from_slice(&[240, 240, 240, alpha]);
        }
    }
    TrayIcon::rgba(SIZE, SIZE, pixels).template(true)
}

fn tray_menu() -> Vec<TrayItem> {
    vec![
        TrayItem::action("snap", "Capture Screen (⌥⇧S)"),
        TrayItem::action("note", "Quick Note (⌥⇧N)"),
        TrayItem::action("inbox", "Open Blurb (⌥⇧T)"),
        TrayItem::action("settings", "Settings (⌘,)"),
        TrayItem::Separator,
        TrayItem::action("hud-pos", "Toggle HUD Position (Bottom / Top)"),
        TrayItem::action("theme", "Cycle Theme (Charcoal / Stone / Matte Clay)"),
        TrayItem::Separator,
        TrayItem::action("quit", "Quit Blurb"),
    ]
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
        let (primary_origin, primary_logical, primary_scale) = displays
            .iter()
            .find(|d| d.primary)
            .or_else(|| displays.first())
            .map(|d| {
                let scale = (d.scale as f32).max(1.0);
                (
                    (d.position.0 as f32 / scale, d.position.1 as f32 / scale),
                    (d.size.0 as f32 / scale, d.size.1 as f32 / scale),
                    scale,
                )
            })
            .unwrap_or(((0.0, 0.0), (1440.0, 900.0), 2.0));

        let init_handles = handles.clone();
        let inbox_spec = AppSpec::<InboxState> {
            fonts: FONTS,
            families: FAMILIES,
            scenes: &[
                ("inbox", |s| {
                    s.theme = ThemePreset::Charcoal;
                    populate_demo_data(s);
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
                ("settings-clay", |s| {
                    s.theme = ThemePreset::MatteClay;
                    populate_demo_data(s);
                    s.show_settings = true;
                    s.settings_tab = SettingsTab::Appearance;
                }),
                ("notch-idle", |s| setup_notch_scene(s, PreviewScene::NotchIdle, NotchMode::Idle, ThemePreset::Charcoal, HudDensity::Standard)),
                ("notch-hover", |s| setup_notch_scene(s, PreviewScene::NotchHover, NotchMode::Hover, ThemePreset::Charcoal, HudDensity::Standard)),
                ("notch-captured", |s| setup_notch_scene(s, PreviewScene::NotchCaptured, NotchMode::Captured, ThemePreset::Charcoal, HudDensity::Standard)),
                ("notch-captured-compact", |s| setup_notch_scene(s, PreviewScene::NotchCaptured, NotchMode::Captured, ThemePreset::Charcoal, HudDensity::Compact)),
                ("notch-captured-clay", |s| setup_notch_scene(s, PreviewScene::NotchCaptured, NotchMode::Captured, ThemePreset::MatteClay, HudDensity::Compact)),
                ("notch-note", |s| setup_notch_scene(s, PreviewScene::NotchNote, NotchMode::NoteComposer, ThemePreset::Charcoal, HudDensity::Standard)),
                ("notch-agent", |s| {
                    setup_notch_scene(
                        s,
                        PreviewScene::NotchAgent,
                        NotchMode::Toast {
                            message: "Triaged 3 captures".into(),
                            is_agent: true,
                        },
                        ThemePreset::Charcoal,
                        HudDensity::Standard,
                    )
                }),
                ("capture", |s| {
                    let mut cs = CaptureOverlayState::new((0.0, 0.0), (720.0, 500.0), 2.0, s.handles.clone());
                    let demo = synthetic_demo_screen(1440, 1000);
                    let px = Pixels::new();
                    px.set(demo.width, demo.height, demo.data);
                    cs.preview_pixels = Some(px);
                    cs.selection = Some([110.0, 92.0, 460.0, 276.0]);
                    s.preview = PreviewScene::CaptureOverlay;
                    s.preview_capture = Some(cs);
                }),
                ("annotate", |s| {
                    s.theme = ThemePreset::Charcoal;
                    populate_demo_data(s);
                    begin_annotate_in_inbox(s, 4);
                    if let Some(ann) = &mut s.annotating {
                        ann.annotations = vec![
                            Annotation { kind: ToolKind::Arrow, x0: 0.25, y0: 0.28, x1: 0.48, y1: 0.44 },
                            Annotation { kind: ToolKind::Rect, x0: 0.44, y0: 0.36, x1: 0.68, y1: 0.62 },
                            Annotation { kind: ToolKind::Blur, x0: 0.16, y0: 0.66, x1: 0.42, y1: 0.74 },
                            Annotation { kind: ToolKind::Highlight, x0: 0.18, y0: 0.20, x1: 0.56, y1: 0.25 },
                        ];
                    }
                }),
            ],
            on_key: Some(inbox_on_key),
            ..AppSpec::new(
                "Blurb",
                (720.0, 540.0),
                || InboxState::new(Arc::new(OnceLock::new())),
                inbox_view,
            )
        };

        let mut app = App::new(inbox_spec)
            .init(move || InboxState::new(init_handles.clone()))
            .titlebar(Titlebar::new(46.0))
            .keep_running()
            .global_shortcut("alt+shift+s", |s, _| {
                trigger_screen_capture(&s.handles);
            })
            .global_shortcut("alt+shift+n", |s, _| {
                if let Some(h) = s.handles.get() {
                    h.notch.update(|n, _| n.enter_note_composer(false));
                    h.notch.fade_in(Duration::from_millis(160));
                }
            })
            .global_shortcut("alt+shift+t", |s, _| {
                let handles = s.handles.clone();
                if let Some(h) = handles.get() {
                    if h.inbox.is_visible() {
                        h.inbox.hide();
                    } else {
                        s.annotating = None;
                        s.show_settings = false;
                        s.reload_from_disk();
                        h.inbox.open();
                        h.inbox.focus();
                    }
                }
            });

        if !start_open {
            app = app.windowless();
        }

        let initial_store = load_store();
        let initial_open = initial_store.open_count();
        let initial_pos = initial_store.hud_position;
        let initial_density = initial_store.hud_density;
        let initial_auto_hide = initial_store.auto_hide_secs;
        let initial_font = initial_store.font;
        let initial_theme = ThemePreset::from_str(&initial_store.theme);

        let notch_handle = app.overlay(
            OverlaySpec::new("SnapNote HUD", NOTCH_CANVAS, notch_view)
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
                .poll(notch_poll)
                .on_key(notch_on_key),
            NotchState::new(
                initial_open,
                initial_theme,
                initial_font,
                initial_pos,
                initial_density,
                initial_auto_hide,
                handles.clone(),
            ),
        );

        let capture_handle = app.overlay(
            OverlaySpec::new("SnapNote Capture", primary_logical, capture_overlay_view)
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
                "SnapNote ready [{} · HUD:{}] · ⌥⇧S Snap · ⌥⇧N Quick Note · ⌥⇧T To-Do Inbox",
                initial_theme.label(),
                initial_pos.label()
            );

            let ipc_handles = handles.clone();
            spawn_ipc_listener(move |cmd| match cmd {
                IpcCommand::Reload => {
                    if let Some(h) = ipc_handles.get() {
                        h.inbox.update(|st, _| st.reload_from_disk());
                    }
                }
                IpcCommand::Notify(msg) => {
                    if let Some(h) = ipc_handles.get() {
                        h.inbox.update(|st, _| st.reload_from_disk());
                        h.notch.update(move |n, _| n.show_toast(msg, true, 3.5));
                        h.notch.fade_in(Duration::from_millis(160));
                    }
                }
                IpcCommand::Snap => trigger_screen_capture(&ipc_handles),
                IpcCommand::QuickNote => {
                    if let Some(h) = ipc_handles.get() {
                        h.notch.update(|n, _| n.enter_note_composer(false));
                        h.notch.fade_in(Duration::from_millis(160));
                    }
                }
                IpcCommand::OpenInbox => open_inbox(&ipc_handles),
            });

            let tray_handles = handles.clone();
            let spec = TraySpec::new("dev.blurb.app", "Blurb", tray_icon())
                .tooltip("Blurb — ⌥⇧S Capture · ⌥⇧N Note · ⌥⇧T Inbox")
                .menu(tray_menu());
            if let Ok(tray) = Tray::new(spec, move |event| match event {
                TrayEvent::Activate { .. } => open_inbox(&tray_handles),
                TrayEvent::Menu(id) => match id.as_str() {
                    "snap" => trigger_screen_capture(&tray_handles),
                    "note" => {
                        if let Some(h) = tray_handles.get() {
                            h.notch.update(|n, _| n.enter_note_composer(false));
                            h.notch.fade_in(Duration::from_millis(160));
                        }
                    }
                    "inbox" => open_inbox(&tray_handles),
                    "settings" => open_settings(&tray_handles),
                    "hud-pos" => {
                        if let Some(h) = tray_handles.get() {
                            h.inbox.update(|st, _| toggle_hud_position(st));
                        }
                    }
                    "theme" => {
                        if let Some(h) = tray_handles.get() {
                            h.inbox.update(|st, _| toggle_theme(st));
                        }
                    }
                    "quit" => {
                        if let Some(h) = tray_handles.get() {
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

        vec![WindowSpec::from_app("snapnote", app)]
    });
}
