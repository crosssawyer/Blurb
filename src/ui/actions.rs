//! Application state and non-blocking controllers for Blurb.
//!
//! All expensive disk & image work (PNG decode/encode, thumbnail downscaling,
//! annotation baking, screenshot capture, directory stat walks) runs off the UI
//! thread so animations and hotkeys stay zero-jank.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use rune::{
    Align, AppHandle, ClipboardContent, ClipboardImage, Key, KeyEvent, OverlayHandle,
    OverlayPlacement, Pixels, ScreenEdge, Shortcut, ShortcutError, ShortcutId, TextEdit, Tx,
};

use crate::imaging::{RgbaBuffer, png_dimensions, synthetic_demo_screen};
use crate::model::{
    BindSlot, CaptureUiStyle, FontPreset, HudDensity, HudFinish, HudPosition, Keybinds, PinDock,
    PinStyle, SoundProfile, StoreData, ToolKind, extract_hashtags, format_shortcut_keycaps,
};
use crate::platform::{
    capture_region_to_png, copy_png_file_to_clipboard, frontmost_app_name,
};
use crate::sound::{
    TactileCue, play_sound, set_haptics_enabled, set_sound_enabled, set_sound_profile,
    set_sound_volume, trigger,
};
use crate::storage::{
    alloc_media_paths, delete_item_files, ensure_dirs, load_store, prune_expired_with_files,
    save_store, save_store_async, storage_stats,
};
use crate::ui::annotate::AnnotateSession;
use crate::ui::capture_overlay::CaptureOverlayState;
use crate::ui::drawer::FilterTab;
use crate::ui::notch::{NotchMode, NotchState};
use crate::ui::onboarding::WizardDemoState;
use crate::ui::pin_overlay::{PIN_TEX_MAX_H, PIN_TEX_MAX_W, PinOverlayState};
use crate::ui::settings::SettingsTab;
use crate::ui::theme::ThemePreset;
use crate::updates::{ReleaseUpdate, check_latest_release};

/// Lock-free shared handles set once at startup — eliminates re-entrant deadlocks.
pub struct SharedHandles {
    pub inbox: AppHandle<InboxState>,
    pub notch: OverlayHandle<NotchState>,
    pub capture: OverlayHandle<CaptureOverlayState>,
    pub pin: OverlayHandle<PinOverlayState>,
    pub primary_logical: (f32, f32),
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
    PinOverlay,
}

pub struct InboxState {
    pub theme: ThemePreset,
    pub hud_position: HudPosition,
    pub show_onboarding: bool,
    pub onboarding_step: usize,
    pub wizard_demo: WizardDemoState,
    pub show_settings: bool,
    pub settings_tab: SettingsTab,
    pub settings_search: TextEdit,
    pub recording_bind: Option<BindSlot>,
    pub shortcut_ids: [Option<ShortcutId>; 3],
    pub store: StoreData,
    pub filter: FilterTab,
    /// Cached indices into `store.items` matching `filter` (rebuilt only on data/tab change).
    pub filtered_indices: Vec<usize>,
    /// Cached count of open to-dos (avoids O(N) scan inside `drawer_view`).
    pub open_count_cached: usize,
    /// Monotonic version passed to `El::virtual_rows_version` so typing/hovering stays O(1).
    pub list_version: u64,
    /// Latest visible row range reported by `El::on_visible_rows` for windowed thumbnail loading.
    pub visible_rows: std::ops::Range<usize>,
    pub quick_add: TextEdit,
    pub thumbs: HashMap<u64, Pixels>,
    pub thumbs_loading: HashSet<u64>,
    /// Cached `(image_file_count, total_bytes)` — refreshed off-thread on mutations, never inside `view()`.
    pub storage_stats: (usize, u64),
    /// Quiet background GitHub Release update status (populated off-thread).
    pub available_update: Option<ReleaseUpdate>,
    pub checking_update: bool,
    pub annotating: Option<AnnotateSession>,
    pub banner: Option<String>,
    pub handles: Arc<OnceLock<SharedHandles>>,
    pub preview: PreviewScene,
    pub preview_notch: Option<NotchState>,
    pub preview_capture: Option<CaptureOverlayState>,
    pub preview_pin: Option<PinOverlayState>,
}

impl InboxState {
    pub fn from_store(store: StoreData, handles: Arc<OnceLock<SharedHandles>>) -> Self {
        let theme = ThemePreset::from_str(&store.theme);
        let hud_position = store.hud_position;
        let show_onboarding = !store.onboarding_done;
        let mut state = Self {
            theme,
            hud_position,
            show_onboarding,
            onboarding_step: 0,
            wizard_demo: WizardDemoState::default(),
            show_settings: false,
            settings_tab: SettingsTab::General,
            settings_search: TextEdit::new(""),
            recording_bind: None,
            shortcut_ids: [None, None, None],
            store,
            filter: FilterTab::Open,
            filtered_indices: Vec::new(),
            open_count_cached: 0,
            list_version: 0,
            visible_rows: 0..24,
            quick_add: TextEdit::new(""),
            thumbs: HashMap::new(),
            thumbs_loading: HashSet::new(),
            storage_stats: (0, 0),
            available_update: None,
            checking_update: false,
            annotating: None,
            banner: None,
            handles,
            preview: PreviewScene::None,
            preview_notch: None,
            preview_capture: None,
            preview_pin: None,
        };
        state.rebuild_filtered_cache();
        state
    }

    /// Recomputes `filtered_indices` and `open_count_cached` in a single pass and bumps
    /// `list_version` so Rune's virtual list reconciles keys only when items or tabs change.
    pub fn rebuild_filtered_cache(&mut self) {
        self.filtered_indices.clear();
        let mut open = 0usize;
        for (idx, item) in self.store.items.iter().enumerate() {
            if item.is_todo && !item.done {
                open += 1;
            }
            if self.filter.matches(item) {
                self.filtered_indices.push(idx);
            }
        }
        self.open_count_cached = open;
        self.list_version = self.list_version.wrapping_add(1);
    }

    pub fn set_filter(&mut self, next: FilterTab) {
        if self.filter == next {
            return;
        }
        self.filter = next;
        self.visible_rows = 0..24;
        self.rebuild_filtered_cache();
        self.refresh_thumbnails_async();
    }

    pub fn on_inbox_visible_rows(&mut self, range: std::ops::Range<usize>) {
        if self.visible_rows != range {
            self.visible_rows = range;
            self.refresh_thumbnails_async();
        }
    }

    pub fn close_settings(&mut self) {
        self.recording_bind = None;
        self.settings_search.clear();
        self.settings_search.focused = false;
        self.show_settings = false;
    }

    pub fn open_onboarding(&mut self) {
        self.recording_bind = None;
        self.onboarding_step = 0;
        self.wizard_demo.reset();
        self.show_onboarding = true;
    }

    pub fn complete_onboarding(&mut self) {
        self.recording_bind = None;
        self.show_onboarding = false;
        self.store.onboarding_done = true;
        save_store_async(&self.store);
    }

    pub fn reload_from_disk(&mut self) {
        self.store = load_store();
        self.hud_position = self.store.hud_position;
        self.theme = ThemePreset::from_str(&self.store.theme);
        set_haptics_enabled(self.store.haptics_enabled);
        set_sound_enabled(self.store.sound_enabled);
        set_sound_volume(self.store.sound_volume);
        set_sound_profile(self.store.sound_profile);
        let exp_pin = self.store.experimental_pin;
        let finish = self.store.hud_finish;
        let pin_style = self.store.pin_style;
        if let Some(h) = self.handles.get() {
            h.notch.update(move |n, _| {
                n.experimental_pin = exp_pin;
                n.finish = finish;
            });
            h.capture.update(move |c, _| c.finish = finish);
            h.pin.update(move |pin, _| {
                pin.style = pin_style;
                pin.sync_overlay_geometry();
            });
        }
        self.rebuild_filtered_cache();
        self.refresh_thumbnails_async();
        self.refresh_storage_stats_async();
        sync_notch_open_count(&self.handles, self.open_count_cached);
    }

    /// Viewport-windowed, bounded, and batched thumbnail loader:
    /// - Decodes PNGs ONLY around the currently visible virtual rows (never all 5,000+ items).
    /// - Caps cached GPU thumbnail textures (`MAX_CACHED_THUMBS`) so VRAM/RAM stays bounded.
    /// - Flushes decoded thumbnails in batches of 8 so opening a huge list never spams UI frames.
    pub fn refresh_thumbnails_async(&mut self) {
        const MAX_CACHED_THUMBS: usize = 160;
        const BATCH_FLUSH: usize = 8;

        let total = self.filtered_indices.len();
        let (win_start, win_end) = if self.visible_rows.is_empty() {
            (0, total.min(40))
        } else {
            (
                self.visible_rows.start.saturating_sub(24).min(total),
                (self.visible_rows.end + 32).min(total),
            )
        };

        let mut window_ids = HashSet::with_capacity(win_end.saturating_sub(win_start));
        let mut pending: Vec<(u64, String)> = Vec::new();
        for &item_idx in &self.filtered_indices[win_start..win_end] {
            if let Some(item) = self.store.items.get(item_idx) {
                window_ids.insert(item.id);
                if let Some(path) = &item.image_path
                    && !path.is_empty()
                    && !self.thumbs.contains_key(&item.id)
                    && !self.thumbs_loading.contains(&item.id)
                {
                    self.thumbs_loading.insert(item.id);
                    pending.push((item.id, path.clone()));
                }
            }
        }

        // Keep memory bounded when scrolling through thousands of screenshots.
        if self.thumbs.len() > MAX_CACHED_THUMBS {
            self.thumbs.retain(|id, _| window_ids.contains(id));
        }
        if self.thumbs_loading.len() > MAX_CACHED_THUMBS {
            self.thumbs_loading.retain(|id| window_ids.contains(id));
        }

        if pending.is_empty() || self.handles.get().is_none() {
            return;
        }
        let handles = self.handles.clone();
        std::thread::spawn(move || {
            let mut batch: Vec<(u64, Option<Pixels>)> = Vec::with_capacity(BATCH_FLUSH);
            for (id, path) in pending {
                let decoded = RgbaBuffer::from_png_file(Path::new(&path))
                    .ok()
                    .map(|buf| {
                        let thumb = buf.thumbnail(160, 112);
                        let px = Pixels::new();
                        px.set(thumb.width, thumb.height, thumb.data);
                        px
                    });
                batch.push((id, decoded));
                if batch.len() >= BATCH_FLUSH {
                    let flush = std::mem::replace(&mut batch, Vec::with_capacity(BATCH_FLUSH));
                    if let Some(h) = handles.get() {
                        h.inbox.update(move |st, _| {
                            for (tid, px_opt) in flush {
                                st.thumbs_loading.remove(&tid);
                                if let Some(px) = px_opt {
                                    st.thumbs.insert(tid, px);
                                }
                            }
                        });
                    }
                }
            }
            if !batch.is_empty()
                && let Some(h) = handles.get()
            {
                h.inbox.update(move |st, _| {
                    for (tid, px_opt) in batch {
                        st.thumbs_loading.remove(&tid);
                        if let Some(px) = px_opt {
                            st.thumbs.insert(tid, px);
                        }
                    }
                });
            }
        });
    }

    /// Computes disk usage stats off the UI thread so `settings_view()` does zero filesystem I/O.
    pub fn refresh_storage_stats_async(&self) {
        let handles = self.handles.clone();
        std::thread::spawn(move || {
            let stats = storage_stats();
            if let Some(h) = handles.get() {
                h.inbox.update(move |st, _| st.storage_stats = stats);
            }
        });
    }

    /// Quietly checks GitHub Releases on a background thread.
    /// When `manual` is false (startup), stays completely silent unless a newer release is found.
    pub fn check_updates_async(&mut self, manual: bool) {
        if self.checking_update {
            return;
        }
        self.checking_update = true;
        let handles = self.handles.clone();
        std::thread::spawn(move || {
            if !manual {
                // Brief startup grace delay so launch stays instant & zero-noise.
                std::thread::sleep(Duration::from_secs(2));
            }
            let result = check_latest_release();
            if let Some(h) = handles.get() {
                h.inbox.update(move |st, _| {
                    st.checking_update = false;
                    match result {
                        Ok(Some(upd)) => {
                            if manual {
                                st.banner = Some(format!("Update available: v{}", upd.version));
                            }
                            st.available_update = Some(upd);
                        }
                        Ok(None) => {
                            st.available_update = None;
                            if manual {
                                st.banner = Some("Blurb is up to date".into());
                            }
                        }
                        Err(()) => {
                            if manual {
                                st.banner =
                                    Some("Could not check GitHub Releases right now".into());
                            }
                        }
                    }
                });
            }
        });
    }
}

pub fn hud_placement(pos: HudPosition) -> OverlayPlacement {
    match pos {
        HudPosition::Bottom => OverlayPlacement::Edge {
            edge: ScreenEdge::Bottom,
            margin: 26.0,
            align: Align::Center,
            inset: 0.0,
        },
        HudPosition::Top => OverlayPlacement::Edge {
            edge: ScreenEdge::Top,
            margin: 42.0,
            align: Align::Center,
            inset: 0.0,
        },
        HudPosition::Notch => OverlayPlacement::Edge {
            edge: ScreenEdge::Top,
            margin: 0.0,
            align: Align::Center,
            inset: 0.0,
        },
    }
}

pub(crate) fn demo_preview_thumb() -> Pixels {
    static DEMO_THUMB: OnceLock<Pixels> = OnceLock::new();
    DEMO_THUMB
        .get_or_init(|| {
            let demo = synthetic_demo_screen(480, 300);
            let thumb = demo.thumbnail(160, 112);
            let px = Pixels::new();
            px.set(thumb.width, thumb.height, thumb.data);
            px
        })
        .clone()
}

/// Pops up a live interactive sample of the post-capture HUD at the active position & style.
pub fn preview_hud(s: &mut InboxState) {
    let pos = s.hud_position;
    let density = s.store.hud_density;
    let finish = s.store.hud_finish;
    let theme = s.theme;
    let font = s.store.font;
    let hide_secs = if s.store.auto_hide_secs > 0 {
        s.store.auto_hide_secs as f64
    } else {
        4.5
    };

    // Prefer the user's latest real screenshot thumbnail & file path if available, else a crisp demo.
    let latest_snap = s.store.items.iter().find(|i| i.has_image());
    let (capture_id, capture_path, dims, app, thumb) = if let Some(item) = latest_snap {
        let px = s
            .thumbs
            .get(&item.id)
            .cloned()
            .unwrap_or_else(demo_preview_thumb);
        (
            Some(item.id),
            item.image_path.clone(),
            (item.image_width.max(840), item.image_height.max(520)),
            item.source_app.clone().or_else(|| Some("Preview".into())),
            px,
        )
    } else {
        // Materialize a tiny demo PNG once in /tmp so even first-run Preview supports drag-out + bubble pop!
        let demo_path = std::env::temp_dir().join("blurb-preview.png");
        if !demo_path.exists()
            && let Ok(bytes) = synthetic_demo_screen(480, 300).encode_png()
        {
            let _ = fs::write(&demo_path, bytes);
        }
        (
            None,
            Some(demo_path.to_string_lossy().into_owned()),
            (840, 520),
            Some("Preview".into()),
            demo_preview_thumb(),
        )
    };

    if s.store.capture_ui_style == CaptureUiStyle::FloatingStack {
        let dock = s.store.pin_dock;
        let style = s.store.pin_style;
        let auto_hide_u64 = s.store.auto_hide_secs;
        let card_px = capture_path
            .as_deref()
            .and_then(|p| RgbaBuffer::from_png_file(Path::new(p)).ok())
            .map(|buf| {
                let scaled = if buf.width > PIN_TEX_MAX_W || buf.height > PIN_TEX_MAX_H {
                    buf.thumbnail(PIN_TEX_MAX_W, PIN_TEX_MAX_H)
                } else {
                    buf
                };
                let px = Pixels::new();
                px.set(scaled.width, scaled.height, scaled.data);
                px
            })
            .unwrap_or(thumb);
        if let Some(h) = s.handles.get() {
            let path_str = capture_path.unwrap_or_default();
            h.pin.refollow_pointer();
            h.pin.update(move |pin, _| {
                pin.dock = dock;
                pin.style = style;
                pin.push_capture_with_hold(
                    capture_id,
                    path_str,
                    card_px,
                    dims,
                    false,
                    auto_hide_u64,
                );
            });
            h.pin.show();
        }
        s.banner = Some(format!(
            "Previewing Floating Stack · {} · {}",
            style.label(),
            dock.label()
        ));
        return;
    }

    if let Some(h) = s.handles.get() {
        h.notch.set_placement(Some(hud_placement(pos)));
        h.notch.update(move |n, _| {
            n.position = pos;
            n.density = density;
            n.finish = finish;
            n.theme = theme;
            n.font = font;
            n.last_capture_id = capture_id;
            n.last_capture_path = capture_path;
            n.last_capture_dims = dims;
            n.last_capture_app = app;
            n.last_thumb = Some(thumb);
            n.pulling_thumb = false;
            n.pull_anchor = None;
            n.pull_delta = [0.0, 0.0];
            n.dragging_thumb = false;
            n.mode = NotchMode::Captured;
            n.trigger_capture_arrival();
            n.schedule_auto_hide(hide_secs);
        });
        h.notch.refollow_pointer();
        h.notch.show();
    }
    s.banner = Some(format!(
        "Previewing {} · {}",
        pos.label(),
        density.label()
    ));
}

pub fn set_capture_ui_style(s: &mut InboxState, style: CaptureUiStyle, tx: &mut Tx) {
    if s.store.capture_ui_style == style {
        return;
    }
    s.store.capture_ui_style = style;
    save_store_async(&s.store);
    trigger(tx, TactileCue::Tick);
    s.banner = Some(format!("Capture UI set to {}", style.label()));
}

pub fn set_pin_dock(s: &mut InboxState, dock: PinDock, tx: &mut Tx) {
    s.store.pin_dock = dock;
    save_store_async(&s.store);
    trigger(tx, TactileCue::Thock);
    if let Some(h) = s.handles.get() {
        h.pin.update(move |pin, _| {
            pin.dock = dock;
            pin.drag_origin = None;
            pin.drag_target_dock = None;
            pin.sync_overlay_geometry();
        });
    }
    s.banner = Some(format!("Floating Stack docked to {}", dock.label()));
}

pub fn set_pin_style(s: &mut InboxState, style: PinStyle, tx: &mut Tx) {
    if s.store.pin_style == style {
        return;
    }
    s.store.pin_style = style;
    save_store_async(&s.store);
    trigger(tx, TactileCue::Tick);
    if let Some(h) = s.handles.get() {
        h.pin.update(move |pin, _| {
            pin.style = style;
            pin.sync_overlay_geometry();
        });
    }
    s.banner = Some(format!("Floating Stack style set to {}", style.label()));
}

pub fn set_theme(s: &mut InboxState, next: ThemePreset) {
    s.theme = next;
    s.store.theme = next.as_str().to_owned();
    save_store_async(&s.store);
    s.banner = Some(format!("Theme changed to {}", next.label()));
    play_sound(TactileCue::Tick);
    if let Some(h) = s.handles.get() {
        h.notch.update(move |n, _| n.theme = next);
        h.pin.update(move |p, _| p.theme = next);
    }
}

pub fn toggle_theme(s: &mut InboxState) {
    set_theme(s, s.theme.next());
}

pub fn set_font(s: &mut InboxState, next: FontPreset) {
    s.store.font = next;
    save_store_async(&s.store);
    s.banner = Some(format!("Font changed to {}", next.label()));
    play_sound(TactileCue::Tick);
    if let Some(h) = s.handles.get() {
        h.notch.update(move |n, _| n.font = next);
        h.pin.update(move |p, _| p.font = next);
    }
}

pub fn set_hud_position(s: &mut InboxState, next: HudPosition) {
    s.hud_position = next;
    s.store.hud_position = next;
    save_store_async(&s.store);
    preview_hud(s);
}

pub fn toggle_hud_position(s: &mut InboxState) {
    set_hud_position(s, s.hud_position.next());
}

pub fn set_hud_density(s: &mut InboxState, next: HudDensity) {
    s.store.hud_density = next;
    save_store_async(&s.store);
    preview_hud(s);
}

pub fn set_hud_finish(s: &mut InboxState, next: HudFinish, tx: &mut Tx) {
    s.store.hud_finish = next;
    save_store_async(&s.store);
    trigger(tx, TactileCue::Tick);
    if let Some(h) = s.handles.get() {
        h.notch.update(move |n, _| n.finish = next);
        h.capture.update(move |c, _| c.finish = next);
    }
    preview_hud(s);
    s.banner = Some(format!("Capture & Notch finish set to {}", next.label()));
}

pub fn set_auto_hide_secs(s: &mut InboxState, secs: u64) {
    s.store.auto_hide_secs = secs;
    save_store_async(&s.store);
    s.banner = Some(if secs == 0 {
        "Post-capture HUD stays until dismissed".into()
    } else {
        format!("Auto-hide set to {secs}s")
    });
    if let Some(h) = s.handles.get() {
        h.notch.update(move |n, _| n.auto_hide_secs = secs);
        h.pin.update(move |pin, _| pin.auto_hide_secs = secs);
    }
}

pub fn set_retention_days(s: &mut InboxState, days: u64) {
    s.store.retention_days = days;
    let pruned = prune_expired_with_files(&mut s.store);
    save_store_async(&s.store);
    if pruned > 0 {
        s.rebuild_filtered_cache();
        s.refresh_thumbnails_async();
    }
    s.refresh_storage_stats_async();
    sync_notch_open_count(&s.handles, s.open_count_cached);
    s.banner = Some(if days == 0 {
        "Auto-delete disabled — keeping captures forever".into()
    } else if pruned > 0 {
        format!("Auto-delete set to {days} days · removed {pruned} expired")
    } else {
        format!("Auto-delete set to {days} days")
    });
}

pub fn toggle_auto_copy(s: &mut InboxState, tx: &mut Tx) {
    s.store.auto_copy = !s.store.auto_copy;
    save_store_async(&s.store);
    trigger(tx, TactileCue::Tick);
    s.banner = Some(if s.store.auto_copy {
        "Automatic clipboard copy enabled".into()
    } else {
        "Automatic clipboard copy disabled".into()
    });
}

pub fn toggle_haptics(s: &mut InboxState, tx: &mut Tx) {
    s.store.haptics_enabled = !s.store.haptics_enabled;
    set_haptics_enabled(s.store.haptics_enabled);
    save_store_async(&s.store);
    trigger(tx, TactileCue::Tick);
    s.banner = Some(if s.store.haptics_enabled {
        "Trackpad haptics enabled".into()
    } else {
        "Trackpad haptics disabled".into()
    });
}

pub fn set_sound_profile_pref(s: &mut InboxState, profile: SoundProfile, tx: &mut Tx) {
    s.store.sound_profile = profile;
    if !s.store.sound_enabled {
        s.store.sound_enabled = true;
        set_sound_enabled(true);
    }
    set_sound_profile(profile);
    save_store_async(&s.store);
    trigger(tx, TactileCue::Shutter);
    s.banner = Some(format!("Sound pack set to {}", profile.label()));
}

pub fn set_sound_level(s: &mut InboxState, percent: u8, tx: &mut Tx) {
    let clamped = percent.min(100);
    s.store.sound_enabled = clamped > 0;
    if clamped > 0 {
        s.store.sound_volume = clamped;
    }
    set_sound_enabled(s.store.sound_enabled);
    set_sound_volume(clamped);
    save_store_async(&s.store);
    if clamped > 0 {
        trigger(tx, TactileCue::Pin);
        s.banner = Some(format!("Sound volume set to {clamped}%"));
    } else {
        crate::sound::haptic(tx, TactileCue::Tick.haptic());
        s.banner = Some("Mechanical sound effects muted".into());
    }
}

pub fn toggle_experimental_pin(s: &mut InboxState, tx: &mut Tx) {
    s.store.experimental_pin = !s.store.experimental_pin;
    let enabled = s.store.experimental_pin;
    save_store_async(&s.store);
    trigger(tx, TactileCue::Tick);
    if let Some(h) = s.handles.get() {
        h.notch.update(move |n, _| n.experimental_pin = enabled);
        if !enabled {
            h.pin.hide();
        }
    }
    s.banner = Some(if enabled {
        "Experimental notch-docked pin enabled".into()
    } else {
        "Experimental notch-docked pin disabled".into()
    });
}

pub fn toggle_show_in_dock(s: &mut InboxState, tx: &mut Tx) {
    s.store.show_in_dock = !s.store.show_in_dock;
    let enabled = s.store.show_in_dock;
    save_store_async(&s.store);
    trigger(tx, TactileCue::Tick);
    if let Some(h) = s.handles.get() {
        h.inbox.set_dock_icon(enabled);
    }
    s.banner = Some(if enabled {
        "Showing Blurb in Dock & ⌘Tab switcher".into()
    } else {
        "Menu bar only (hidden from Dock)".into()
    });
}

pub fn copy_mcp_config(s: &mut InboxState, tx: &mut Tx) {
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "blurb".into());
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
    s.rebuild_filtered_cache();
    save_store_async(&s.store);
    s.refresh_storage_stats_async();
    sync_notch_open_count(&s.handles, s.open_count_cached);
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
        h.capture.refollow_pointer();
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
/// selected screen rectangle via OS capture off-thread, copies directly to clipboard,
/// and reveals the bottom-center (or top) HUD.
pub fn finish_region_capture(s: &mut CaptureOverlayState, rect: [f32; 4]) {
    let rx = (s.display_origin.0 + rect[0]).round() as i32;
    let ry = (s.display_origin.1 + rect[1]).round() as i32;
    let rw = rect[2].round().max(1.0) as u32;
    let rh = rect[3].round().max(1.0) as u32;
    let source_app = s.source_app.clone();
    let handles = s.handles.clone();

    s.active = false;
    s.selection = None;
    if let Some(h) = handles.get() {
        // Release keyboard focus immediately on mouse-up so the user can paste & type in
        // their active app with zero delay.
        h.capture.release_keys();
        h.capture.hide();
    }

    std::thread::spawn(move || {
        // Let the capture overlay frame order out while concurrently preparing dirs & store.
        let settle_start = Instant::now();
        let _ = ensure_dirs();
        let mut store = load_store();
        let elapsed = settle_start.elapsed();
        if elapsed < Duration::from_millis(20) {
            std::thread::sleep(Duration::from_millis(20) - elapsed);
        }

        let auto_copy = store.auto_copy;
        let auto_hide_u64 = store.auto_hide_secs;
        let auto_hide = auto_hide_u64 as f64;
        let ui_style = store.capture_ui_style;
        let saved_dock = store.pin_dock;
        let saved_style = store.pin_style;
        let id = store.next_id.max(1);
        let (raw_path, exported_path) = alloc_media_paths(id);

        let png_bytes = match capture_region_to_png(rx, ry, rw, rh, &exported_path) {
            Ok(bytes) => bytes,
            Err(err) => {
                eprintln!("blurb capture error: {err}");
                if let Some(h) = handles.get() {
                    h.notch.update(move |n, _| n.show_toast(err, true, 4.0));
                    h.notch.fade_in(Duration::from_millis(140));
                }
                return;
            }
        };

        // Tactile mechanical shutter click immediately as the frame lands.
        play_sound(TactileCue::Shutter);

        // Push PNG onto NSPasteboard immediately via Rune's native clipboard path BEFORE
        // thumbnail decoding, disk metadata writes, or storage stats so ⌘V works right away.
        // Only fall back to AppleScript if native PNG decoding failed (avoids a slow 200ms
        // osascript process overwriting the pasteboard mid-paste).
        if auto_copy {
            if let (Some(img), Some(h)) = (ClipboardImage::from_png(png_bytes.clone()), handles.get()) {
                h.notch.update(move |_, tx| {
                    tx.copy_rich(ClipboardContent::new("").with_image(img));
                });
            } else {
                let clip_path = exported_path.clone();
                std::thread::spawn(move || {
                    let _ = copy_png_file_to_clipboard(&clip_path);
                });
            }
        }

        // APFS clone / OS copy avoids duplicating multi-MB PNG bytes in RAM.
        let copy_src = exported_path.clone();
        let copy_dst = raw_path.clone();
        std::thread::spawn(move || {
            let _ = fs::copy(&copy_src, &copy_dst);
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
        save_store_async(&store);

        // Single PNG decode in memory powers both the Inbox thumb AND (in Floating Stack mode)
        // the crisp card texture — zero extra disk reads, zero double-decoding.
        let decoded_buf = RgbaBuffer::from_png_bytes(&png_bytes).ok();
        let thumb_px = decoded_buf.as_ref().map(|buf| {
            let thumb = buf.thumbnail(160, 112);
            let px = Pixels::new();
            px.set(thumb.width, thumb.height, thumb.data);
            px
        });
        let stack_card_px = if ui_style == CaptureUiStyle::FloatingStack {
            decoded_buf.map(|buf| {
                let scaled = if buf.width > PIN_TEX_MAX_W || buf.height > PIN_TEX_MAX_H {
                    buf.thumbnail(PIN_TEX_MAX_W, PIN_TEX_MAX_H)
                } else {
                    buf
                };
                let px = Pixels::new();
                px.set(scaled.width, scaled.height, scaled.data);
                px
            })
        } else {
            None
        };

        if let Some(h) = handles.get() {
            let item_id = item.id;
            let exported_path_str = exported_path.to_string_lossy().into_owned();
            if ui_style == CaptureUiStyle::FloatingStack
                && let Some(card_px) = stack_card_px
            {
                h.pin.refollow_pointer();
                h.pin.update(move |pin, tx| {
                    crate::sound::haptic(tx, TactileCue::Shutter.haptic());
                    pin.dock = saved_dock;
                    pin.style = saved_style;
                    pin.push_capture_with_hold(
                        Some(item_id),
                        exported_path_str,
                        card_px,
                        (px_w, px_h),
                        false,
                        auto_hide_u64,
                    );
                });
                h.pin.show();
            } else {
                let notch_thumb = thumb_px.clone();
                // Reveal the post-capture HUD WITHOUT calling `request_keys()` so the user's
                // active app keeps keyboard focus uninterrupted for instant ⌘V + typing.
                h.notch.update(move |n, tx| {
                    crate::sound::haptic(tx, TactileCue::Shutter.haptic());
                    n.open_todos = open_count;
                    n.auto_hide_secs = auto_hide_u64;
                    n.last_capture_id = Some(item_id);
                    n.last_capture_path = Some(exported_path_str);
                    n.last_capture_dims = (px_w, px_h);
                    n.last_capture_app = source_app;
                    n.last_thumb = notch_thumb;
                    n.pulling_thumb = false;
                    n.pull_anchor = None;
                    n.pull_delta = [0.0, 0.0];
                    n.dragging_thumb = false;
                    n.pop_progress = None;
                    n.mode = NotchMode::Captured;
                    n.trigger_capture_arrival();
                    n.schedule_auto_hide(auto_hide);
                });
                h.notch.refollow_pointer();
                h.notch.show();
            }

            let updated_stats = storage_stats();
            // Move the already-loaded `store` straight into InboxState — zero JSON re-read on main thread.
            h.inbox.update(move |st, _| {
                st.store = store;
                st.rebuild_filtered_cache();
                st.storage_stats = updated_stats;
                if let Some(t) = thumb_px {
                    st.thumbs.insert(item_id, t);
                }
                st.banner = Some(if auto_copy {
                    format!("Captured {px_w}×{px_h} · Copied to clipboard")
                } else {
                    format!("Captured {px_w}×{px_h}")
                });
            });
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
        for t in extract_hashtags(&blurb) {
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
        h.inbox.update(move |st, _| {
            st.store = store;
            st.rebuild_filtered_cache();
            st.refresh_thumbnails_async();
        });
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
            st.store = store;
            st.rebuild_filtered_cache();
            st.banner = Some("Added capture to To-Dos".into());
        });
    }
    open
}

pub fn promote_item_in_inbox(s: &mut InboxState, id: u64, tx: &mut Tx) {
    if let Some(item) = s.store.items.iter_mut().find(|i| i.id == id) {
        item.is_todo = true;
        item.done = false;
    }
    s.rebuild_filtered_cache();
    save_store_async(&s.store);
    trigger(tx, TactileCue::Check);
    sync_notch_open_count(&s.handles, s.open_count_cached);
    s.banner = Some("Added capture to To-Dos".into());
}

/// Tears a screenshot off into the always-on-top Pinned Floating Snap reference overlay.
pub fn pin_capture_path(
    handles: &Arc<OnceLock<SharedHandles>>,
    item_id: Option<u64>,
    path: String,
    fallback_dims: (u32, u32),
) {
    let handles = handles.clone();
    std::thread::spawn(move || {
        let decoded = RgbaBuffer::from_png_file(Path::new(&path)).ok();
        let (dims, px) = match decoded {
            Some(buf) => {
                let dims = (buf.width, buf.height);
                // Cap GPU card texture at 768×540 (2× Retina for compact card) so VRAM stays light.
                let view_buf = if buf.width > PIN_TEX_MAX_W || buf.height > PIN_TEX_MAX_H {
                    buf.thumbnail(PIN_TEX_MAX_W, PIN_TEX_MAX_H)
                } else {
                    buf
                };
                let px = Pixels::new();
                px.set(view_buf.width, view_buf.height, view_buf.data);
                (dims, Some(px))
            }
            None => (fallback_dims, None),
        };
        let Some(px) = px else {
            return;
        };
        if let Some(h) = handles.get() {
            h.pin.refollow_pointer();
            h.pin.update(move |pin, tx| {
                pin.push_capture(item_id, path, px, dims);
                trigger(tx, TactileCue::Pin);
            });
            h.pin.fade_in(Duration::from_millis(140));
        }
    });
}

/// Pins an existing Inbox item's exported PNG into the floating reference card.
pub fn pin_item_in_inbox(s: &mut InboxState, id: u64) {
    let Some(item) = s.store.items.iter().find(|i| i.id == id) else {
        return;
    };
    let Some(path) = item.image_path.clone().filter(|p| !p.is_empty()) else {
        return;
    };
    let dims = (item.image_width, item.image_height);
    pin_capture_path(&s.handles, Some(id), path, dims);
    s.banner = Some("Pinned capture on screen".into());
}

/// Copies the active top pinned snap's PNG back to clipboard off-thread with a brief flash.
pub fn copy_pin_image(s: &mut PinOverlayState, tx: &mut Tx) {
    let Some(path) = s
        .top()
        .map(|c| c.image_path.clone())
        .filter(|p| !p.is_empty())
    else {
        return;
    };
    s.copied_flash = true;
    trigger(tx, TactileCue::Check);
    let handles = s.handles.clone();
    std::thread::spawn(move || {
        let clip_img = fs::read(&path).ok().and_then(ClipboardImage::from_png);
        if let (Some(img), Some(h)) = (clip_img, handles.get()) {
            h.pin.update(move |_, tx| {
                tx.copy_rich(ClipboardContent::new("").with_image(img));
            });
        } else {
            let _ = copy_png_file_to_clipboard(Path::new(&path));
        }
        std::thread::sleep(Duration::from_millis(1100));
        if let Some(h) = handles.get() {
            h.pin.update(|p, _| p.copied_flash = false);
        }
    });
}

pub fn open_inbox(handles: &Arc<OnceLock<SharedHandles>>) {
    if let Some(h) = handles.get() {
        h.inbox.update(|st, _| {
            st.annotating = None;
            st.close_settings();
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
            st.close_settings();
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
    let max_w = 660.0_f32;
    let max_h = 360.0_f32;
    let scale = (max_w / buf.width.max(1) as f32)
        .min(max_h / buf.height.max(1) as f32)
        .min(1.0);
    let stage_size = (
        (buf.width as f32 * scale).round().max(180.0),
        (buf.height as f32 * scale).round().max(120.0),
    );
    // Keep a stage-sized 2× Retina RGBA copy so live blur mosaic recomputes in <1ms while dragging.
    let base_preview = buf.thumbnail(1320, 720);
    let px = Pixels::new();

    s.close_settings();
    let mut session = AnnotateSession {
        item_id: item.id,
        tool: ToolKind::Arrow,
        annotations: item.annotations.clone(),
        active_drag: None,
        base_preview,
        preview_pixels: px,
        note: TextEdit::new(&item.blurb),
        add_to_todo: item.is_todo,
        stage_size,
    };
    session.refresh_blur_preview();
    s.annotating = Some(session);
}

/// Persists note/annotations immediately and bakes privacy blurs + PNG encoding +
/// clipboard copy on a background thread so saving Retina captures never freezes the UI.
pub fn save_annotations_and_copy(s: &mut InboxState, tx: &mut Tx) {
    let Some(ann) = s.annotating.take() else {
        return;
    };
    let Some(item) = s.store.items.iter_mut().find(|i| i.id == ann.item_id) else {
        return;
    };
    item.blurb = ann.note.text.trim().to_owned();
    item.is_todo = ann.add_to_todo || !item.blurb.is_empty();
    item.annotations = ann.annotations.clone();
    for t in extract_hashtags(&item.blurb) {
        if !item.tags.contains(&t) {
            item.tags.push(t);
        }
    }

    let item_id = item.id;
    let annotations = item.annotations.clone();
    let raw_src = item
        .raw_image_path
        .clone()
        .or_else(|| item.image_path.clone());
    let export_dst = item.image_path.clone();

    s.rebuild_filtered_cache();
    save_store_async(&s.store);
    trigger(tx, TactileCue::Save);
    sync_notch_open_count(&s.handles, s.open_count_cached);
    s.banner = Some("Saved and copied to clipboard".into());

    let handles = s.handles.clone();
    if let (Some(src), Some(dst)) = (raw_src, export_dst) {
        std::thread::spawn(move || {
            if let Ok(raw_buf) = RgbaBuffer::from_png_file(Path::new(&src)) {
                let baked = raw_buf.with_annotations(&annotations);
                if let Ok(png) = baked.encode_png() {
                    let _ = fs::write(&dst, &png);
                    if let (Some(img), Some(h)) = (ClipboardImage::from_png(png), handles.get()) {
                        h.inbox.update(move |_, tx| {
                            tx.copy_rich(ClipboardContent::new("").with_image(img));
                        });
                    } else {
                        let _ = copy_png_file_to_clipboard(Path::new(&dst));
                    }
                    let thumb = baked.thumbnail(160, 112);
                    let px = Pixels::new();
                    px.set(thumb.width, thumb.height, thumb.data);
                    let pin_buf = if baked.width > 1920 || baked.height > 1440 {
                        baked.thumbnail(1920, 1440)
                    } else {
                        baked
                    };
                    let pin_px = Pixels::new();
                    pin_px.set(pin_buf.width, pin_buf.height, pin_buf.data);
                    let updated_stats = storage_stats();

                    if let Some(h) = handles.get() {
                        h.inbox.update(move |st, _| {
                            st.thumbs.insert(item_id, px);
                            st.storage_stats = updated_stats;
                        });
                        // If this capture is currently pinned on screen, refresh it live with the baked edits!
                        h.pin.update(move |pin, _| {
                            for card in &mut pin.stack {
                                if card.item_id == Some(item_id) {
                                    card.pixels = Some(pin_px.clone());
                                }
                            }
                        });
                        h.notch.update(|n, _| n.show_toast("Saved and copied", false, 1.8));
                        h.notch.fade_in(Duration::from_millis(140));
                    }
                }
            }
        });
    } else if let Some(h) = s.handles.get() {
        h.notch.update(|n, _| n.show_toast("Saved", false, 1.8));
        h.notch.fade_in(Duration::from_millis(140));
    }
}

pub fn toggle_item_done(s: &mut InboxState, id: u64, tx: &mut Tx) {
    if let Some(item) = s.store.items.iter_mut().find(|i| i.id == id) {
        item.done = !item.done;
    }
    s.rebuild_filtered_cache();
    save_store_async(&s.store);
    trigger(tx, TactileCue::Check);
    sync_notch_open_count(&s.handles, s.open_count_cached);
}

pub fn delete_item(s: &mut InboxState, id: u64) {
    if let Some(item) = s.store.items.iter().find(|i| i.id == id) {
        delete_item_files(item);
    }
    s.store.items.retain(|i| i.id != id);
    s.thumbs.remove(&id);
    s.rebuild_filtered_cache();
    save_store_async(&s.store);
    s.refresh_storage_stats_async();
    sync_notch_open_count(&s.handles, s.open_count_cached);
}

/// Copies an item's PNG image off the UI thread so large Retina files never hitch a frame.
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
    trigger(tx, TactileCue::Check);
    s.banner = Some("Copied to clipboard".into());
    let handles = s.handles.clone();
    std::thread::spawn(move || {
        let clip_img = fs::read(&path).ok().and_then(ClipboardImage::from_png);
        if let (Some(img), Some(h)) = (clip_img, handles.get()) {
            h.inbox.update(move |_, tx| {
                tx.copy_rich(ClipboardContent::new("").with_image(img));
            });
        } else {
            let _ = copy_png_file_to_clipboard(Path::new(&path));
        }
    });
}

pub fn submit_inbox_quick_add(s: &mut InboxState, tx: &mut Tx) {
    let text = s.quick_add.text.trim().to_owned();
    if text.is_empty() {
        return;
    }
    s.store
        .add_item(text, Vec::new(), Some("Inbox".into()), None, None, (0, 0), true);
    s.quick_add.clear();
    s.rebuild_filtered_cache();
    save_store_async(&s.store);
    trigger(tx, TactileCue::Save);
    sync_notch_open_count(&s.handles, s.open_count_cached);
}

// ---------------------------------------------------------------------------
// Adjustable Global & Post-Capture Keybinds (Live Re-registration)
// ---------------------------------------------------------------------------

fn global_slot_index(slot: BindSlot) -> Option<usize> {
    match slot {
        BindSlot::Capture => Some(0),
        BindSlot::QuickNote => Some(1),
        BindSlot::ToggleInbox => Some(2),
        _ => None,
    }
}

pub fn register_global_slot(
    inbox: &AppHandle<InboxState>,
    slot: BindSlot,
    accel: &str,
) -> Result<ShortcutId, String> {
    let shortcut: Shortcut = accel
        .parse()
        .map_err(|_| format!("Invalid shortcut \"{accel}\""))?;
    let res = match slot {
        BindSlot::Capture => inbox.register_shortcut(shortcut.clone(), |s, _| {
            trigger_screen_capture(&s.handles);
        }),
        BindSlot::QuickNote => inbox.register_shortcut(shortcut.clone(), |s, _| {
            if let Some(h) = s.handles.get() {
                h.notch.update(|n, _| n.enter_note_composer(false));
                h.notch.fade_in(Duration::from_millis(160));
            }
        }),
        BindSlot::ToggleInbox => inbox.register_shortcut(shortcut.clone(), |s, _| {
            let handles = s.handles.clone();
            if let Some(h) = handles.get() {
                if h.inbox.is_visible() {
                    h.inbox.hide();
                } else {
                    s.annotating = None;
                    s.close_settings();
                    s.reload_from_disk();
                    h.inbox.open();
                    h.inbox.focus();
                }
            }
        }),
        _ => return Err("Not a global shortcut slot".into()),
    };
    res.map_err(|err| match err {
        ShortcutError::Conflict => match inbox.shortcut_owner(&shortcut) {
            Some(owner) => format!("{} is already used by {owner}", format_shortcut_keycaps(accel)),
            None => format!("{} is already in use by another app", format_shortcut_keycaps(accel)),
        },
        other => format!("Could not bind {}: {other:?}", format_shortcut_keycaps(accel)),
    })
}

pub fn register_all_global_shortcuts(
    inbox: &AppHandle<InboxState>,
    keybinds: &Keybinds,
) -> [Option<ShortcutId>; 3] {
    let mut ids = [None, None, None];
    for slot in BindSlot::GLOBAL {
        if let Some(idx) = global_slot_index(slot) {
            match register_global_slot(inbox, slot, keybinds.get(slot)) {
                Ok(id) => ids[idx] = Some(id),
                Err(e) => eprintln!("blurb shortcut warning ({}): {e}", slot.label()),
            }
        }
    }
    ids
}

fn sync_notch_keybinds(handles: &Arc<OnceLock<SharedHandles>>, keybinds: Keybinds) {
    if let Some(h) = handles.get() {
        h.notch.update(move |n, _| n.keybinds = keybinds);
    }
}

pub fn toggle_recording_bind(s: &mut InboxState, slot: BindSlot) {
    if s.recording_bind == Some(slot) {
        s.recording_bind = None;
    } else {
        s.recording_bind = Some(slot);
        s.banner = Some(if slot.is_global() {
            format!("Press new shortcut for \"{}\" (Esc to cancel)", slot.label())
        } else {
            format!("Press a single letter/number for \"{}\" (Esc to cancel)", slot.label())
        });
    }
}

fn key_event_to_global_accel(ev: &KeyEvent, base: Option<char>) -> Option<String> {
    let key_name: String = match &ev.key {
        Key::Modifier { .. } | Key::Escape => return None,
        Key::Function(n) if (1..=24).contains(n) => format!("f{n}"),
        Key::Command(c) => char_to_key_name(*c)?,
        Key::Enter => "enter".into(),
        Key::Tab => "tab".into(),
        Key::Backspace => "backspace".into(),
        Key::Delete => "delete".into(),
        Key::Up => "up".into(),
        Key::Down => "down".into(),
        Key::Left => "left".into(),
        Key::Right => "right".into(),
        Key::Text(t) => {
            if let Some(ch) = base.or_else(|| t.chars().next()) {
                char_to_key_name(ch)?
            } else {
                return None;
            }
        }
        _ => return None,
    };

    let is_fn_key = matches!(ev.key, Key::Function(_));
    let has_mod = ev.mods.ctrl || ev.mods.alt || ev.mods.cmd || ev.mods.logo;
    if !has_mod && !is_fn_key {
        return None;
    }

    let mut parts: Vec<&str> = Vec::new();
    if ev.mods.ctrl {
        parts.push("ctrl");
    }
    if ev.mods.alt {
        parts.push("alt");
    }
    if ev.mods.shift {
        parts.push("shift");
    }
    if ev.mods.cmd || ev.mods.logo {
        parts.push("super");
    }
    parts.push(&key_name);
    let accel = parts.join("+");
    accel.parse::<Shortcut>().ok().map(|s| s.to_string())
}

fn char_to_key_name(c: char) -> Option<String> {
    let lc = c.to_ascii_lowercase();
    match lc {
        'a'..='z' | '0'..='9' => Some(lc.to_string()),
        ' ' => Some("space".into()),
        ',' => Some("comma".into()),
        '.' => Some("period".into()),
        '/' => Some("slash".into()),
        '-' => Some("minus".into()),
        '=' => Some("equal".into()),
        '[' => Some("bracketleft".into()),
        ']' => Some("bracketright".into()),
        ';' => Some("semicolon".into()),
        '\'' => Some("quote".into()),
        '`' => Some("backquote".into()),
        '\\' => Some("backslash".into()),
        _ => None,
    }
}

fn key_event_to_single_hud_key(ev: &KeyEvent, base: Option<char>) -> Option<String> {
    if ev.mods.ctrl || ev.mods.alt || ev.mods.cmd || ev.mods.logo {
        return None;
    }
    match &ev.key {
        Key::Text(t) => {
            let ch = base.or_else(|| t.chars().next())?.to_ascii_lowercase();
            if ch.is_ascii_alphanumeric() {
                Some(ch.to_string())
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Handles a keypress while the user is recording a custom keybind in Settings → Shortcuts.
pub fn handle_record_bind_key(s: &mut InboxState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(slot) = s.recording_bind else {
        return false;
    };
    if ev.key == Key::Escape {
        s.recording_bind = None;
        s.banner = None;
        return true;
    }
    if matches!(ev.key, Key::Modifier { .. }) {
        return true;
    }

    if slot.is_global() {
        let Some(accel) = key_event_to_global_accel(ev, tx.key_base()) else {
            s.banner = Some("Include ⌘, ⌥, or ⌃ (or use a Function key)".into());
            return true;
        };
        for other in BindSlot::GLOBAL {
            if other != slot && s.store.keybinds.get(other) == accel {
                s.banner = Some(format!(
                    "{} is already assigned to \"{}\"",
                    format_shortcut_keycaps(&accel),
                    other.label()
                ));
                return true;
            }
        }

        let old_accel = s.store.keybinds.get(slot).to_owned();
        if let (Some(idx), Some(h)) = (global_slot_index(slot), s.handles.get()) {
            if let Some(old_id) = s.shortcut_ids[idx].take() {
                let _ = h.inbox.unregister_shortcut(old_id);
            }
            match register_global_slot(&h.inbox, slot, &accel) {
                Ok(new_id) => {
                    s.shortcut_ids[idx] = Some(new_id);
                }
                Err(err) => {
                    // Restore previous shortcut so the user never loses a working bind.
                    if let Ok(restored) = register_global_slot(&h.inbox, slot, &old_accel) {
                        s.shortcut_ids[idx] = Some(restored);
                    }
                    s.recording_bind = None;
                    s.banner = Some(err);
                    return true;
                }
            }
        }

        s.store.keybinds.set(slot, accel.clone());
        save_store_async(&s.store);
        sync_notch_keybinds(&s.handles, s.store.keybinds.clone());
        s.recording_bind = None;
        s.banner = Some(format!(
            "Updated \"{}\" to {}",
            slot.label(),
            format_shortcut_keycaps(&accel)
        ));
        true
    } else {
        let Some(ch) = key_event_to_single_hud_key(ev, tx.key_base()) else {
            s.banner = Some("Press a single letter or number key (no modifiers)".into());
            return true;
        };
        for other in BindSlot::HUD {
            if other != slot && s.store.keybinds.get(other) == ch {
                s.banner = Some(format!(
                    "{} is already assigned to \"{}\"",
                    ch.to_uppercase(),
                    other.label()
                ));
                return true;
            }
        }
        s.store.keybinds.set(slot, ch.clone());
        save_store_async(&s.store);
        sync_notch_keybinds(&s.handles, s.store.keybinds.clone());
        s.recording_bind = None;
        s.banner = Some(format!(
            "Updated \"{}\" to {}",
            slot.label(),
            ch.to_uppercase()
        ));
        true
    }
}

pub fn reset_keybinds(s: &mut InboxState) {
    s.recording_bind = None;
    let defaults = Keybinds::default();
    if let Some(h) = s.handles.get() {
        for slot_id in &mut s.shortcut_ids {
            if let Some(id) = slot_id.take() {
                let _ = h.inbox.unregister_shortcut(id);
            }
        }
        s.shortcut_ids = register_all_global_shortcuts(&h.inbox, &defaults);
    }
    s.store.keybinds = defaults.clone();
    save_store_async(&s.store);
    sync_notch_keybinds(&s.handles, defaults);
    s.banner = Some("Shortcuts reset to defaults".into());
}
