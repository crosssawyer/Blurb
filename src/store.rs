//! Local-first JSON store and Unix-socket IPC for SnapNote.
//!
//! Stores notes, to-dos, and annotated/redacted screenshots under
//! `~/.local/share/snapnote/` (or `$SNAPNOTE_DIR`) so both the Rune UI and
//! CLI/MCP AI agents share one live, atomic source of truth.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rune_json::{Value, parse_owned, to_string_pretty};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    Arrow,
    Rect,
    Blur,
    Highlight,
}

impl ToolKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Arrow => "arrow",
            Self::Rect => "rect",
            Self::Blur => "blur",
            Self::Highlight => "highlight",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "rect" => Self::Rect,
            "blur" => Self::Blur,
            "highlight" => Self::Highlight,
            _ => Self::Arrow,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Arrow => "Arrow",
            Self::Rect => "Box",
            Self::Blur => "Blur",
            Self::Highlight => "Highlight",
        }
    }
}

/// Normalized annotation geometry in `[0.0, 1.0]` relative to the screenshot dimensions.
#[derive(Clone, Debug, PartialEq)]
pub struct Annotation {
    pub kind: ToolKind,
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Annotation {
    pub fn to_json(&self) -> Value {
        Value::Object(vec![
            ("kind".into(), Value::String(self.kind.as_str().into())),
            ("x0".into(), Value::Float(f64::from(self.x0))),
            ("y0".into(), Value::Float(f64::from(self.y0))),
            ("x1".into(), Value::Float(f64::from(self.x1))),
            ("y1".into(), Value::Float(f64::from(self.y1))),
        ])
    }

    pub fn from_json(v: &Value) -> Option<Self> {
        let obj = v.as_object()?;
        let get = |k: &str| obj.iter().find(|(key, _)| key == k).map(|(_, val)| val);
        Some(Self {
            kind: ToolKind::from_str(get("kind")?.as_str()?),
            x0: get("x0")?.as_f64()? as f32,
            y0: get("y0")?.as_f64()? as f32,
            x1: get("x1")?.as_f64()? as f32,
            y1: get("y1")?.as_f64()? as f32,
        })
    }
}

#[derive(Clone, Debug)]
pub struct CaptureItem {
    pub id: u64,
    pub blurb: String,
    pub is_todo: bool,
    pub done: bool,
    pub tags: Vec<String>,
    pub created_unix: u64,
    pub source_app: Option<String>,
    /// Safe exported PNG (includes annotations & baked privacy blurs). Agents & clipboard use this.
    pub image_path: Option<String>,
    /// Original un-annotated PNG so re-annotation stays non-destructive.
    pub raw_image_path: Option<String>,
    pub image_width: u32,
    pub image_height: u32,
    pub annotations: Vec<Annotation>,
    pub agent_notes: Option<String>,
}

impl CaptureItem {
    pub fn has_image(&self) -> bool {
        self.image_path.as_deref().is_some_and(|p| !p.is_empty())
    }

    pub fn display_title(&self) -> String {
        if !self.blurb.trim().is_empty() {
            self.blurb.trim().to_owned()
        } else if self.has_image() {
            match &self.source_app {
                Some(app) if !app.is_empty() => {
                    format!("Screenshot from {app} ({}×{})", self.image_width, self.image_height)
                }
                _ => format!("Screenshot ({}×{})", self.image_width, self.image_height),
            }
        } else {
            format!("Note #{}", self.id)
        }
    }

    pub fn relative_time(&self) -> String {
        let now = unix_now();
        let diff = now.saturating_sub(self.created_unix);
        if diff < 60 {
            "just now".into()
        } else if diff < 3600 {
            format!("{}m ago", diff / 60)
        } else if diff < 86_400 {
            format!("{}h ago", diff / 3600)
        } else {
            format!("{}d ago", diff / 86_400)
        }
    }

    pub fn to_json(&self) -> Value {
        let mut fields = vec![
            ("id".into(), Value::Uint(self.id)),
            ("blurb".into(), Value::String(self.blurb.clone())),
            ("is_todo".into(), Value::Bool(self.is_todo)),
            ("done".into(), Value::Bool(self.done)),
            (
                "tags".into(),
                Value::Array(self.tags.iter().cloned().map(Value::String).collect()),
            ),
            ("created_unix".into(), Value::Uint(self.created_unix)),
            ("image_width".into(), Value::Uint(u64::from(self.image_width))),
            ("image_height".into(), Value::Uint(u64::from(self.image_height))),
            (
                "annotations".into(),
                Value::Array(self.annotations.iter().map(Annotation::to_json).collect()),
            ),
        ];
        if let Some(app) = &self.source_app {
            fields.push(("source_app".into(), Value::String(app.clone())));
        }
        if let Some(img) = &self.image_path {
            fields.push(("image_path".into(), Value::String(img.clone())));
        }
        if let Some(raw) = &self.raw_image_path {
            fields.push(("raw_image_path".into(), Value::String(raw.clone())));
        }
        if let Some(notes) = &self.agent_notes {
            fields.push(("agent_notes".into(), Value::String(notes.clone())));
        }
        Value::Object(fields)
    }

    pub fn from_json(v: &Value) -> Option<Self> {
        let obj = v.as_object()?;
        let get = |k: &str| obj.iter().find(|(key, _)| key == k).map(|(_, val)| val);
        let id = get("id")?.as_u64()?;
        let blurb = get("blurb").and_then(Value::as_str).unwrap_or("").to_owned();
        let done = get("done").and_then(Value::as_bool).unwrap_or(false);
        let tags = get("tags")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let created_unix = get("created_unix").and_then(Value::as_u64).unwrap_or(0);
        let source_app = get("source_app").and_then(Value::as_str).map(str::to_owned);
        let image_path = get("image_path").and_then(Value::as_str).map(str::to_owned);
        let raw_image_path = get("raw_image_path").and_then(Value::as_str).map(str::to_owned);
        let image_width = get("image_width").and_then(Value::as_u64).unwrap_or(0) as u32;
        let image_height = get("image_height").and_then(Value::as_u64).unwrap_or(0) as u32;
        let annotations = get("annotations")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(Annotation::from_json).collect())
            .unwrap_or_default();
        let agent_notes = get("agent_notes").and_then(Value::as_str).map(str::to_owned);
        // Legacy records without `is_todo`: keep text notes & captioned captures in To-Dos,
        // keep bare screenshots in Snaps history only.
        let has_img = image_path.as_deref().is_some_and(|p| !p.is_empty());
        let is_todo = get("is_todo")
            .and_then(Value::as_bool)
            .unwrap_or_else(|| !blurb.trim().is_empty() || !has_img);
        Some(Self {
            id,
            blurb,
            is_todo,
            done,
            tags,
            created_unix,
            source_app,
            image_path,
            raw_image_path,
            image_width,
            image_height,
            annotations,
            agent_notes,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HudPosition {
    #[default]
    Bottom,
    TopNotch,
}

impl HudPosition {
    pub fn toggle(self) -> Self {
        match self {
            Self::Bottom => Self::TopNotch,
            Self::TopNotch => Self::Bottom,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bottom => "bottom",
            Self::TopNotch => "notch",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "notch" | "top" => Self::TopNotch,
            _ => Self::Bottom,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Bottom => "BOTTOM",
            Self::TopNotch => "NOTCH",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HudDensity {
    #[default]
    Standard,
    Compact,
}

impl HudDensity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Compact => "compact",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "compact" | "minimal" => Self::Compact,
            _ => Self::Standard,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Compact => "Compact",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FontPreset {
    #[default]
    GeistSf,
    SfMono,
    Geist,
    GeistMono,
}

impl FontPreset {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GeistSf => "geist_sf",
            Self::SfMono => "sf_mono",
            Self::Geist => "geist",
            Self::GeistMono => "geist_mono",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "sf_mono" | "sfmono" => Self::SfMono,
            "geist" | "sans" => Self::Geist,
            "geist_mono" | "geist-mono" => Self::GeistMono,
            _ => Self::GeistSf,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::GeistSf => "Geist + SF",
            Self::SfMono => "SF Mono",
            Self::Geist => "Geist",
            Self::GeistMono => "Geist Mono",
        }
    }
}

#[derive(Clone, Debug)]
pub struct StoreData {
    pub next_id: u64,
    pub hud_position: HudPosition,
    pub hud_density: HudDensity,
    pub theme: String,
    pub font: FontPreset,
    pub auto_hide_secs: u64,
    pub auto_copy: bool,
    /// Auto-delete items & screenshots older than this many days (`0` = keep forever).
    pub retention_days: u64,
    pub items: Vec<CaptureItem>,
}

impl Default for StoreData {
    fn default() -> Self {
        Self {
            next_id: 1,
            hud_position: HudPosition::Bottom,
            hud_density: HudDensity::Standard,
            theme: "charcoal".into(),
            font: FontPreset::GeistSf,
            auto_hide_secs: 5,
            auto_copy: true,
            retention_days: 7,
            items: Vec::new(),
        }
    }
}

impl StoreData {
    pub fn open_count(&self) -> usize {
        self.items.iter().filter(|i| i.is_todo && !i.done).count()
    }

    pub fn done_count(&self) -> usize {
        self.items.iter().filter(|i| i.is_todo && i.done).count()
    }

    /// Removes items (and their PNG files on disk) older than `self.retention_days`.
    /// Returns the number of expired items removed. `retention_days == 0` disables pruning.
    pub fn prune_expired(&mut self) -> usize {
        if self.retention_days == 0 {
            return 0;
        }
        let now = unix_now();
        let max_age_secs = self.retention_days.saturating_mul(86_400);
        let before = self.items.len();
        let mut kept = Vec::with_capacity(self.items.len());
        for item in self.items.drain(..) {
            let age = now.saturating_sub(item.created_unix);
            if item.created_unix > 0 && age > max_age_secs {
                delete_item_files(&item);
            } else {
                kept.push(item);
            }
        }
        self.items = kept;
        before.saturating_sub(self.items.len())
    }

    pub fn add_item(
        &mut self,
        blurb: String,
        extra_tags: Vec<String>,
        source_app: Option<String>,
        image_path: Option<String>,
        raw_image_path: Option<String>,
        image_size: (u32, u32),
        is_todo: bool,
    ) -> CaptureItem {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        let mut tags = extract_hashtags(&blurb);
        for t in extra_tags {
            let clean = t.trim().trim_start_matches('#').to_lowercase();
            if !clean.is_empty() && !tags.contains(&clean) {
                tags.push(clean);
            }
        }
        let item = CaptureItem {
            id,
            blurb: blurb.trim().to_owned(),
            is_todo,
            done: false,
            tags,
            created_unix: unix_now(),
            source_app,
            image_path,
            raw_image_path,
            image_width: image_size.0,
            image_height: image_size.1,
            annotations: Vec::new(),
            agent_notes: None,
        };
        self.items.insert(0, item.clone());
        item
    }

    pub fn to_json(&self) -> Value {
        Value::Object(vec![
            ("version".into(), Value::Uint(1)),
            ("next_id".into(), Value::Uint(self.next_id.max(1))),
            ("hud_position".into(), Value::String(self.hud_position.as_str().into())),
            ("hud_density".into(), Value::String(self.hud_density.as_str().into())),
            ("theme".into(), Value::String(self.theme.clone())),
            ("font".into(), Value::String(self.font.as_str().into())),
            ("auto_hide_secs".into(), Value::Uint(self.auto_hide_secs)),
            ("auto_copy".into(), Value::Bool(self.auto_copy)),
            ("retention_days".into(), Value::Uint(self.retention_days)),
            (
                "items".into(),
                Value::Array(self.items.iter().map(CaptureItem::to_json).collect()),
            ),
        ])
    }

    pub fn from_json(v: &Value) -> Self {
        let Some(obj) = v.as_object() else {
            return Self::default();
        };
        let get = |k: &str| obj.iter().find(|(key, _)| key == k).map(|(_, val)| val);
        let items: Vec<CaptureItem> = get("items")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(CaptureItem::from_json).collect())
            .unwrap_or_default();
        let max_id = items.iter().map(|i| i.id).max().unwrap_or(0);
        let next_id = get("next_id")
            .and_then(Value::as_u64)
            .unwrap_or(max_id + 1)
            .max(max_id + 1);
        let hud_position = get("hud_position")
            .and_then(Value::as_str)
            .map(HudPosition::from_str)
            .unwrap_or_default();
        let hud_density = get("hud_density")
            .and_then(Value::as_str)
            .map(HudDensity::from_str)
            .unwrap_or_default();
        let theme = get("theme")
            .and_then(Value::as_str)
            .unwrap_or("charcoal")
            .to_owned();
        let font = get("font")
            .and_then(Value::as_str)
            .map(FontPreset::from_str)
            .unwrap_or_default();
        let auto_hide_secs = match get("auto_hide_secs").and_then(Value::as_u64) {
            Some(0) => 0,
            Some(v) => v.clamp(3, 30),
            None => 5,
        };
        let auto_copy = get("auto_copy").and_then(Value::as_bool).unwrap_or(true);
        let retention_days = get("retention_days")
            .and_then(Value::as_u64)
            .unwrap_or(7);
        Self {
            next_id,
            hud_position,
            hud_density,
            theme,
            font,
            auto_hide_secs,
            auto_copy,
            retention_days,
            items,
        }
    }
}

pub fn data_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("BLURB_DIR")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom);
    }
    if let Ok(custom) = std::env::var("SNAPNOTE_DIR")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(home).join("Documents/Blurb")
}

pub fn media_dir() -> PathBuf {
    data_dir().join("Screenshots")
}

pub fn store_path() -> PathBuf {
    data_dir().join("notes.json")
}

pub fn socket_path() -> PathBuf {
    if let Ok(custom) = std::env::var("BLURB_DIR")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom).join("blurb.sock");
    }
    if let Ok(custom) = std::env::var("SNAPNOTE_DIR")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom).join("blurb.sock");
    }
    PathBuf::from("/tmp/blurb-ipc.sock")
}

pub fn ensure_dirs() -> std::io::Result<()> {
    fs::create_dir_all(media_dir())
}

/// Deletes exported and raw PNG files associated with an item (best-effort).
pub fn delete_item_files(item: &CaptureItem) {
    if let Some(p) = &item.image_path {
        let _ = fs::remove_file(p);
    }
    if let Some(p) = &item.raw_image_path {
        let _ = fs::remove_file(p);
    }
}

/// Returns `(png_file_count, total_bytes)` currently stored in `~/Documents/Blurb/Screenshots`.
pub fn storage_stats() -> (usize, u64) {
    let Ok(entries) = fs::read_dir(media_dir()) else {
        return (0, 0);
    };
    let mut count = 0usize;
    let mut bytes = 0u64;
    for entry in entries.flatten() {
        if let Ok(meta) = entry.metadata()
            && meta.is_file()
        {
            count += 1;
            bytes = bytes.saturating_add(meta.len());
        }
    }
    (count, bytes)
}

/// Formats a byte size cleanly for Settings (`1.4 MB`, `320 KB`, `0 KB`).
pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{} KB", bytes / 1024)
    } else if bytes == 0 {
        "0 KB".into()
    } else {
        "1 KB".into()
    }
}

/// Opens `~/Documents/Blurb` in macOS Finder (ensuring the folder exists first).
pub fn open_data_dir() {
    let _ = ensure_dirs();
    let dir = data_dir();
    let _ = std::process::Command::new("open").arg(dir).spawn();
}

/// One-time migration from legacy `~/.local/share/snapnote/store.json` into `~/Documents/Blurb/`.
fn migrate_legacy_store_if_needed() {
    if std::env::var("BLURB_DIR").is_ok() || std::env::var("SNAPNOTE_DIR").is_ok() {
        return;
    }
    if store_path().exists() {
        return;
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    let legacy_store = PathBuf::from(home).join(".local/share/snapnote/store.json");
    let Ok(raw) = fs::read_to_string(&legacy_store) else {
        return;
    };
    let Ok(val) = parse_owned(&raw) else {
        return;
    };
    let mut data = StoreData::from_json(&val);
    let _ = ensure_dirs();
    for item in &mut data.items {
        if let Some(old_img) = item.image_path.clone()
            && let Some(name) = Path::new(&old_img).file_name()
        {
            let new_dst = media_dir().join(name);
            if fs::copy(&old_img, &new_dst).is_ok() {
                item.image_path = Some(new_dst.to_string_lossy().into_owned());
            }
        }
        if let Some(old_raw) = item.raw_image_path.clone()
            && let Some(name) = Path::new(&old_raw).file_name()
        {
            let new_dst = media_dir().join(name);
            if fs::copy(&old_raw, &new_dst).is_ok() {
                item.raw_image_path = Some(new_dst.to_string_lossy().into_owned());
            }
        }
    }
    let _ = save_store(&data);
}

pub fn load_store() -> StoreData {
    migrate_legacy_store_if_needed();
    let path = store_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return StoreData::default();
    };
    let mut data = match parse_owned(&raw) {
        Ok(val) => StoreData::from_json(&val),
        Err(_) => StoreData::default(),
    };
    if data.prune_expired() > 0 {
        let _ = save_store(&data);
    }
    data
}

pub fn save_store(data: &StoreData) -> std::io::Result<()> {
    ensure_dirs()?;
    let path = store_path();
    let tmp = path.with_extension("json.tmp");
    let json = to_string_pretty(&data.to_json())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
    fs::write(&tmp, json.as_bytes())?;
    fs::rename(&tmp, &path)?;
    Ok(())
}

pub fn extract_hashtags(text: &str) -> Vec<String> {
    let mut tags = Vec::new();
    for word in text.split_whitespace() {
        if let Some(rest) = word.strip_prefix('#') {
            let clean: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
                .collect::<String>()
                .to_lowercase();
            if !clean.is_empty() && !tags.contains(&clean) {
                tags.push(clean);
            }
        }
    }
    tags
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn alloc_media_paths(id: u64) -> (PathBuf, PathBuf) {
    let dir = media_dir();
    let raw = dir.join(format!("snap-{id}-raw.png"));
    let exported = dir.join(format!("snap-{id}.png"));
    (raw, exported)
}

/// Messages sent from CLI / MCP processes to the running SnapNote GUI via Unix socket.
#[derive(Clone, Debug)]
pub enum IpcCommand {
    Reload,
    Notify(String),
    Snap,
    QuickNote,
    OpenInbox,
}

pub fn send_ipc(cmd: &str) {
    let path = socket_path();
    if let Ok(mut stream) = UnixStream::connect(&path) {
        let _ = writeln!(stream, "{cmd}");
    }
}

pub fn spawn_ipc_listener(on_command: impl Fn(IpcCommand) + Send + 'static) {
    let _ = ensure_dirs();
    let path = socket_path();
    let _ = fs::remove_file(&path);
    let Ok(listener) = UnixListener::bind(&path) else {
        return;
    };
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { break };
            let reader = BufReader::new(stream);
            for line in reader.lines().map_while(Result::ok) {
                let trimmed = line.trim();
                if trimmed == "reload" {
                    on_command(IpcCommand::Reload);
                } else if trimmed == "snap" {
                    on_command(IpcCommand::Snap);
                } else if trimmed == "note" {
                    on_command(IpcCommand::QuickNote);
                } else if trimmed == "inbox" {
                    on_command(IpcCommand::OpenInbox);
                } else if let Some(msg) = trimmed.strip_prefix("notify ") {
                    on_command(IpcCommand::Notify(msg.to_owned()));
                }
            }
        }
    });
}

pub fn copy_external_image_into_media(src: &Path, id: u64) -> std::io::Result<(PathBuf, PathBuf)> {
    ensure_dirs()?;
    let (raw, exported) = alloc_media_paths(id);
    fs::copy(src, &raw)?;
    fs::copy(src, &exported)?;
    Ok((raw, exported))
}
