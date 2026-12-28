//! Pure domain models and JSON serialization for Blurb.
//!
//! Zero filesystem or UI dependencies — all persistence and OS integration
//! live in `storage`, `ipc`, and `platform`.

use std::time::{SystemTime, UNIX_EPOCH};

use rune_json::Value;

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
        let mut kind = None;
        let mut x0 = None;
        let mut y0 = None;
        let mut x1 = None;
        let mut y1 = None;
        for (key, val) in obj {
            match key.as_str() {
                "kind" => kind = val.as_str().map(ToolKind::from_str),
                "x0" => x0 = val.as_f64().map(|n| n as f32),
                "y0" => y0 = val.as_f64().map(|n| n as f32),
                "x1" => x1 = val.as_f64().map(|n| n as f32),
                "y1" => y1 = val.as_f64().map(|n| n as f32),
                _ => {}
            }
        }
        Some(Self {
            kind: kind?,
            x0: x0?,
            y0: y0?,
            x1: x1?,
            y1: y1?,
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

    pub fn relative_time_at(&self, now: u64) -> String {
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
        let mut id = None;
        let mut blurb = String::new();
        let mut is_todo_raw = None;
        let mut done = false;
        let mut tags = Vec::new();
        let mut created_unix = 0u64;
        let mut source_app = None;
        let mut image_path = None;
        let mut raw_image_path = None;
        let mut image_width = 0u32;
        let mut image_height = 0u32;
        let mut annotations = Vec::new();
        let mut agent_notes = None;

        for (key, val) in obj {
            match key.as_str() {
                "id" => id = val.as_u64(),
                "blurb" => {
                    if let Some(s) = val.as_str() {
                        blurb = s.to_owned();
                    }
                }
                "is_todo" => is_todo_raw = val.as_bool(),
                "done" => done = val.as_bool().unwrap_or(false),
                "tags" => {
                    if let Some(arr) = val.as_array() {
                        tags = arr
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect();
                    }
                }
                "created_unix" => created_unix = val.as_u64().unwrap_or(0),
                "source_app" => source_app = val.as_str().map(str::to_owned),
                "image_path" => image_path = val.as_str().map(str::to_owned),
                "raw_image_path" => raw_image_path = val.as_str().map(str::to_owned),
                "image_width" => image_width = val.as_u64().unwrap_or(0) as u32,
                "image_height" => image_height = val.as_u64().unwrap_or(0) as u32,
                "annotations" => {
                    if let Some(arr) = val.as_array() {
                        annotations = arr.iter().filter_map(Annotation::from_json).collect();
                    }
                }
                "agent_notes" => agent_notes = val.as_str().map(str::to_owned),
                _ => {}
            }
        }

        let id = id?;
        // Legacy records without `is_todo`: keep text notes & captioned captures in To-Dos,
        // keep bare screenshots in Snaps history only.
        let has_img = image_path.as_deref().is_some_and(|p| !p.is_empty());
        let is_todo = is_todo_raw.unwrap_or_else(|| !blurb.trim().is_empty() || !has_img);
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
    Top,
    Notch,
}

impl HudPosition {
    pub fn next(self) -> Self {
        match self {
            Self::Bottom => Self::Top,
            Self::Top => Self::Notch,
            Self::Notch => Self::Bottom,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bottom => "bottom",
            Self::Top => "top",
            Self::Notch => "notch",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "top" => Self::Top,
            "notch" => Self::Notch,
            _ => Self::Bottom,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Bottom => "Bottom",
            Self::Top => "Top",
            Self::Notch => "Notch",
        }
    }
}

/// Whole-app post-capture UI mode: classic Blurb Notch/Floating HUD vs. Floating Stack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaptureUiStyle {
    /// Classic Blurb Notch / Floating Pill HUD.
    #[default]
    Hud,
    /// Floating Stack: captures land directly into a hovering stack at any screen edge or corner.
    FloatingStack,
}

impl CaptureUiStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hud => "hud",
            Self::FloatingStack => "floating_stack",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "floating_stack" | "stack" => Self::FloatingStack,
            _ => Self::Hud,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hud => "Classic HUD",
            Self::FloatingStack => "Floating Stack",
        }
    }
}

/// Visual chrome presentation for the Floating Stack / Pinned preview window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PinStyle {
    /// Clean edge-to-edge preview at rest; controls float in smoothly only on hover.
    #[default]
    Clean,
    /// Framed dark-glass window with a persistent top header bar and bezel.
    Framed,
}

impl PinStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::Framed => "framed",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "framed" | "header" | "classic" => Self::Framed,
            _ => Self::Clean,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Clean => "Clean",
            Self::Framed => "Framed",
        }
    }
}

/// Magnetic screen dock zone where the Floating Stack / Pinned captures hover
/// (4 screen corners + Top Middle).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PinDock {
    /// Top-left corner of the screen (default).
    #[default]
    TopLeft,
    /// Top middle (right below the MacBook notch / menu bar).
    BelowNotch,
    /// Top-right corner of the screen.
    TopRight,
    /// Bottom-left corner of the screen.
    BottomLeft,
    /// Bottom-right corner of the screen.
    BottomRight,
}

impl PinDock {
    pub const ALL: [PinDock; 5] = [
        PinDock::TopLeft,
        PinDock::BelowNotch,
        PinDock::TopRight,
        PinDock::BottomLeft,
        PinDock::BottomRight,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::TopLeft => "top_left",
            Self::BelowNotch => "below_notch",
            Self::TopRight => "top_right",
            Self::BottomLeft => "bottom_left",
            Self::BottomRight => "bottom_right",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "top_left" | "left" => Self::TopLeft,
            "below_notch" | "notch" | "top_middle" => Self::BelowNotch,
            "top_right" | "right" => Self::TopRight,
            "bottom_left" => Self::BottomLeft,
            "bottom_right" => Self::BottomRight,
            _ => Self::TopLeft,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::TopLeft => "Top Left",
            Self::BelowNotch => "Top Middle",
            Self::TopRight => "Top Right",
            Self::BottomLeft => "Bottom Left",
            Self::BottomRight => "Bottom Right",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::TopLeft => "Top Left",
            Self::BelowNotch => "Top Mid",
            Self::TopRight => "Top Right",
            Self::BottomLeft => "Bot Left",
            Self::BottomRight => "Bot Right",
        }
    }
}

/// Acoustic sound pack for captures, pins, stack switches, and UI detents.
/// Each pack preserves distinct impact weights across Shutter, Pin, PopOff, Check, Save, and Tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SoundProfile {
    /// Crisp mechanical camera leaf-shutter and studio clicks.
    #[default]
    Classic,
    /// Deep, woody PBT mechanical keyboard thock across all impacts.
    Thock,
    /// Smooth, marbly, lubed-linear ceramic acoustics.
    Creamy,
    /// Crisp, minimalist crystalline glass micro-tones.
    Glass,
}

impl SoundProfile {
    pub const ALL: [SoundProfile; 4] = [
        SoundProfile::Classic,
        SoundProfile::Thock,
        SoundProfile::Creamy,
        SoundProfile::Glass,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Thock => "thock",
            Self::Creamy => "creamy",
            Self::Glass => "glass",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "thock" => Self::Thock,
            "creamy" => Self::Creamy,
            "glass" => Self::Glass,
            _ => Self::Classic,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Thock => "Thock",
            Self::Creamy => "Creamy",
            Self::Glass => "Glass",
        }
    }
}

/// Measured physical MacBook camera-housing dimensions in logical points.
/// Falls back cleanly to standard MacBook Pro proportions (`192 × 32`) on non-notch displays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotchGeometry {
    pub width: f32,
    pub height: f32,
    pub has_hardware_notch: bool,
}

impl Default for NotchGeometry {
    fn default() -> Self {
        Self {
            width: 192.0,
            height: 32.0,
            has_hardware_notch: false,
        }
    }
}

impl NotchGeometry {
    pub fn from_macos_areas(
        safe_top: f32,
        aux_left: Option<[f64; 4]>,
        aux_right: Option<[f64; 4]>,
    ) -> Self {
        let has_hw = safe_top > 4.0 && aux_left.is_some() && aux_right.is_some();
        let width = match (aux_left, aux_right) {
            (Some(l), Some(r)) => ((r[0] - (l[0] + l[2])) as f32).clamp(160.0, 240.0),
            _ => 192.0,
        };
        let height = if safe_top > 4.0 {
            safe_top.clamp(28.0, 44.0)
        } else {
            32.0
        };
        Self {
            width,
            height,
            has_hardware_notch: has_hw,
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
pub enum HudFinish {
    #[default]
    Clean,
    TitaniumAfterburner,
    MetallicCaustic,
}

impl HudFinish {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::TitaniumAfterburner => "afterburner",
            Self::MetallicCaustic => "caustic",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "afterburner" | "titanium_afterburner" => Self::TitaniumAfterburner,
            "caustic" | "metallic_caustic" => Self::MetallicCaustic,
            _ => Self::Clean,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Clean => "Clean",
            Self::TitaniumAfterburner => "Titanium Afterburner",
            Self::MetallicCaustic => "Metallic Caustic",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Clean => "Clean",
            Self::TitaniumAfterburner => "Afterburner",
            Self::MetallicCaustic => "Metallic Caustic",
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindSlot {
    Capture,
    QuickNote,
    ToggleInbox,
    HudNote,
    HudTodo,
    HudAnnotate,
    HudPin,
}

impl BindSlot {
    pub const GLOBAL: [Self; 3] = [Self::Capture, Self::QuickNote, Self::ToggleInbox];
    pub const HUD: [Self; 4] = [Self::HudNote, Self::HudTodo, Self::HudAnnotate, Self::HudPin];

    pub fn is_global(self) -> bool {
        matches!(self, Self::Capture | Self::QuickNote | Self::ToggleInbox)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Capture => "Capture screen region",
            Self::QuickNote => "Quick note",
            Self::ToggleInbox => "Toggle inbox window",
            Self::HudNote => "Attach note to latest capture",
            Self::HudTodo => "Add latest capture to To-Dos",
            Self::HudAnnotate => "Annotate or blur latest capture",
            Self::HudPin => "Pin latest capture floating on screen",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keybinds {
    pub capture: String,
    pub quick_note: String,
    pub toggle_inbox: String,
    pub hud_note: String,
    pub hud_todo: String,
    pub hud_annotate: String,
    pub hud_pin: String,
}

impl Default for Keybinds {
    fn default() -> Self {
        Self {
            capture: "alt+shift+s".into(),
            quick_note: "alt+shift+n".into(),
            toggle_inbox: "alt+shift+t".into(),
            hud_note: "n".into(),
            hud_todo: "t".into(),
            hud_annotate: "a".into(),
            hud_pin: "p".into(),
        }
    }
}

impl Keybinds {
    pub fn get(&self, slot: BindSlot) -> &str {
        match slot {
            BindSlot::Capture => &self.capture,
            BindSlot::QuickNote => &self.quick_note,
            BindSlot::ToggleInbox => &self.toggle_inbox,
            BindSlot::HudNote => &self.hud_note,
            BindSlot::HudTodo => &self.hud_todo,
            BindSlot::HudAnnotate => &self.hud_annotate,
            BindSlot::HudPin => &self.hud_pin,
        }
    }

    pub fn set(&mut self, slot: BindSlot, value: String) {
        match slot {
            BindSlot::Capture => self.capture = value,
            BindSlot::QuickNote => self.quick_note = value,
            BindSlot::ToggleInbox => self.toggle_inbox = value,
            BindSlot::HudNote => self.hud_note = value,
            BindSlot::HudTodo => self.hud_todo = value,
            BindSlot::HudAnnotate => self.hud_annotate = value,
            BindSlot::HudPin => self.hud_pin = value,
        }
    }

    pub fn display(&self, slot: BindSlot) -> String {
        format_shortcut_keycaps(self.get(slot))
    }

    pub fn to_json(&self) -> Value {
        Value::Object(vec![
            ("capture".into(), Value::String(self.capture.clone())),
            ("quick_note".into(), Value::String(self.quick_note.clone())),
            ("toggle_inbox".into(), Value::String(self.toggle_inbox.clone())),
            ("hud_note".into(), Value::String(self.hud_note.clone())),
            ("hud_todo".into(), Value::String(self.hud_todo.clone())),
            ("hud_annotate".into(), Value::String(self.hud_annotate.clone())),
            ("hud_pin".into(), Value::String(self.hud_pin.clone())),
        ])
    }

    pub fn from_json(v: &Value) -> Self {
        let mut kb = Self::default();
        let Some(obj) = v.as_object() else {
            return kb;
        };
        let get = |k: &str| {
            obj.iter()
                .find(|(key, _)| key == k)
                .and_then(|(_, val)| val.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        if let Some(s) = get("capture") {
            kb.capture = s;
        }
        if let Some(s) = get("quick_note") {
            kb.quick_note = s;
        }
        if let Some(s) = get("toggle_inbox") {
            kb.toggle_inbox = s;
        }
        if let Some(s) = get("hud_note") {
            kb.hud_note = s.to_lowercase();
        }
        if let Some(s) = get("hud_todo") {
            kb.hud_todo = s.to_lowercase();
        }
        if let Some(s) = get("hud_annotate") {
            kb.hud_annotate = s.to_lowercase();
        }
        if let Some(s) = get("hud_pin") {
            kb.hud_pin = s.to_lowercase();
        }
        kb
    }
}

/// Formats a canonical Rune accelerator (`"alt+shift+s"`, `"super+shift+4"`, `"n"`) into
/// crisp macOS keycap glyphs in Apple HIG modifier order (`⌃⌥⇧⌘`).
pub fn format_shortcut_keycaps(accel: &str) -> String {
    let mut ctrl = false;
    let mut alt = false;
    let mut shift = false;
    let mut cmd = false;
    let mut key_part = String::new();

    for raw in accel.split('+') {
        let p = raw.trim().to_ascii_lowercase();
        match p.as_str() {
            "ctrl" | "control" => ctrl = true,
            "alt" | "opt" | "option" => alt = true,
            "shift" => shift = true,
            "super" | "cmd" | "command" | "meta" | "logo" | "mod" => cmd = true,
            "space" | "spacebar" => key_part = "Space".into(),
            "enter" | "return" => key_part = "↩".into(),
            "tab" => key_part = "⇥".into(),
            "backspace" => key_part = "⌫".into(),
            "delete" => key_part = "⌦".into(),
            "escape" | "esc" => key_part = "Esc".into(),
            "up" => key_part = "↑".into(),
            "down" => key_part = "↓".into(),
            "left" => key_part = "←".into(),
            "right" => key_part = "→".into(),
            "comma" => key_part = ",".into(),
            "period" => key_part = ".".into(),
            "slash" => key_part = "/".into(),
            "minus" => key_part = "-".into(),
            "equal" | "plus" => key_part = "=".into(),
            "bracketleft" => key_part = "[".into(),
            "bracketright" => key_part = "]".into(),
            "semicolon" => key_part = ";".into(),
            "quote" => key_part = "'".into(),
            "backquote" => key_part = "`".into(),
            "backslash" => key_part = "\\".into(),
            other if !other.is_empty() => key_part = other.to_uppercase(),
            _ => {}
        }
    }

    let mut out = String::new();
    if ctrl {
        out.push('⌃');
    }
    if alt {
        out.push('⌥');
    }
    if shift {
        out.push('⇧');
    }
    if cmd {
        out.push('⌘');
    }
    out.push_str(&key_part);
    out
}

#[derive(Clone, Debug)]
pub struct StoreData {
    pub next_id: u64,
    pub hud_position: HudPosition,
    pub hud_density: HudDensity,
    pub hud_finish: HudFinish,
    /// Whole-app post-capture UI mode: Classic HUD or Floating Stack.
    pub capture_ui_style: CaptureUiStyle,
    /// Saved screen edge/corner dock location for the Floating Stack / Pinned captures.
    pub pin_dock: PinDock,
    /// Visual presentation of the Floating Stack window (`Clean` hover-only vs `Framed`).
    pub pin_style: PinStyle,
    pub theme: String,
    pub font: FontPreset,
    pub auto_hide_secs: u64,
    pub auto_copy: bool,
    /// Enable macOS Force Touch trackpad haptics on notch pop-off, capture, and key detents.
    pub haptics_enabled: bool,
    /// Enable subtle procedural mechanical acoustic clicks (shutter, pop-off, pin, check).
    pub sound_enabled: bool,
    /// Mechanical sound volume percentage (`0..=100`, default `75`).
    pub sound_volume: u8,
    /// Acoustic profile (`Classic` shutter/clicks vs. deep mechanical `Thock`).
    pub sound_profile: SoundProfile,
    /// Experimental: allow pinning captures docked below the notch (`false` by default).
    pub experimental_pin: bool,
    /// Show Blurb in the macOS Dock & ⌘Tab switcher alongside the menu bar icon (`true` by default).
    pub show_in_dock: bool,
    /// Auto-delete items & screenshots older than this many days (`0` = keep forever).
    pub retention_days: u64,
    /// Set to `true` once the user completes or skips the first-run Setup Wizard.
    pub onboarding_done: bool,
    pub keybinds: Keybinds,
    pub items: Vec<CaptureItem>,
}

impl Default for StoreData {
    fn default() -> Self {
        Self {
            next_id: 1,
            hud_position: HudPosition::Bottom,
            hud_density: HudDensity::Standard,
            hud_finish: HudFinish::Clean,
            capture_ui_style: CaptureUiStyle::Hud,
            pin_dock: PinDock::TopLeft,
            pin_style: PinStyle::Clean,
            theme: "charcoal".into(),
            font: FontPreset::GeistSf,
            auto_hide_secs: 5,
            auto_copy: true,
            haptics_enabled: true,
            sound_enabled: true,
            sound_volume: 75,
            sound_profile: SoundProfile::Classic,
            experimental_pin: false,
            show_in_dock: true,
            retention_days: 7,
            onboarding_done: false,
            keybinds: Keybinds::default(),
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

    /// Removes and returns items older than `self.retention_days` at timestamp `now`.
    /// Returns an empty `Vec` when `retention_days == 0`.
    pub fn take_expired_at(&mut self, now: u64) -> Vec<CaptureItem> {
        if self.retention_days == 0 {
            return Vec::new();
        }
        let max_age_secs = self.retention_days.saturating_mul(86_400);
        let mut kept = Vec::with_capacity(self.items.len());
        let mut expired = Vec::new();
        for item in self.items.drain(..) {
            let age = now.saturating_sub(item.created_unix);
            if item.created_unix > 0 && age > max_age_secs {
                expired.push(item);
            } else {
                kept.push(item);
            }
        }
        self.items = kept;
        expired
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
            ("hud_finish".into(), Value::String(self.hud_finish.as_str().into())),
            ("capture_ui_style".into(), Value::String(self.capture_ui_style.as_str().into())),
            ("pin_dock".into(), Value::String(self.pin_dock.as_str().into())),
            ("pin_style".into(), Value::String(self.pin_style.as_str().into())),
            ("theme".into(), Value::String(self.theme.clone())),
            ("font".into(), Value::String(self.font.as_str().into())),
            ("auto_hide_secs".into(), Value::Uint(self.auto_hide_secs)),
            ("auto_copy".into(), Value::Bool(self.auto_copy)),
            ("haptics_enabled".into(), Value::Bool(self.haptics_enabled)),
            ("sound_enabled".into(), Value::Bool(self.sound_enabled)),
            ("sound_volume".into(), Value::Uint(u64::from(self.sound_volume))),
            ("sound_profile".into(), Value::String(self.sound_profile.as_str().into())),
            ("experimental_pin".into(), Value::Bool(self.experimental_pin)),
            ("show_in_dock".into(), Value::Bool(self.show_in_dock)),
            ("retention_days".into(), Value::Uint(self.retention_days)),
            ("onboarding_done".into(), Value::Bool(self.onboarding_done)),
            ("keybinds".into(), self.keybinds.to_json()),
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
        let hud_finish = get("hud_finish")
            .and_then(Value::as_str)
            .map(HudFinish::from_str)
            .unwrap_or_default();
        let capture_ui_style = get("capture_ui_style")
            .and_then(Value::as_str)
            .map(CaptureUiStyle::from_str)
            .unwrap_or_default();
        let pin_dock = get("pin_dock")
            .and_then(Value::as_str)
            .map(PinDock::from_str)
            .unwrap_or_default();
        let pin_style = get("pin_style")
            .and_then(Value::as_str)
            .map(PinStyle::from_str)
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
        let haptics_enabled = get("haptics_enabled")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let sound_enabled = get("sound_enabled")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let sound_volume = get("sound_volume")
            .and_then(Value::as_u64)
            .map(|v| v.min(100) as u8)
            .unwrap_or(75);
        let sound_profile = get("sound_profile")
            .and_then(Value::as_str)
            .map(SoundProfile::from_str)
            .unwrap_or_default();
        let experimental_pin = get("experimental_pin")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let show_in_dock = get("show_in_dock")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let retention_days = get("retention_days")
            .and_then(Value::as_u64)
            .unwrap_or(7);
        let onboarding_done = get("onboarding_done")
            .and_then(Value::as_bool)
            .unwrap_or(!items.is_empty());
        let keybinds = get("keybinds")
            .map(Keybinds::from_json)
            .unwrap_or_default();
        Self {
            next_id,
            hud_position,
            hud_density,
            hud_finish,
            capture_ui_style,
            pin_dock,
            pin_style,
            theme,
            font,
            auto_hide_secs,
            auto_copy,
            haptics_enabled,
            sound_enabled,
            sound_volume,
            sound_profile,
            experimental_pin,
            show_in_dock,
            retention_days,
            onboarding_done,
            keybinds,
            items,
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_unique_normalized_hashtags() {
        let tags = extract_hashtags("Check #Rail, #EXEC-1, #rail and #hr_team!");
        assert_eq!(tags, vec!["rail", "exec-1", "hr_team"]);
    }

    #[test]
    fn store_json_roundtrip_preserves_settings_and_items() {
        let mut store = StoreData {
            hud_position: HudPosition::Notch,
            hud_density: HudDensity::Compact,
            capture_ui_style: CaptureUiStyle::FloatingStack,
            pin_dock: PinDock::BottomRight,
            pin_style: PinStyle::Framed,
            sound_profile: SoundProfile::Thock,
            theme: "clay".into(),
            font: FontPreset::SfMono,
            auto_hide_secs: 10,
            auto_copy: false,
            retention_days: 30,
            ..Default::default()
        };
        store.add_item(
            "Verify corridor #rail".into(),
            vec!["exec".into()],
            Some("Chrome".into()),
            Some("/tmp/a.png".into()),
            Some("/tmp/a-raw.png".into()),
            (800, 600),
            true,
        );
        let round = StoreData::from_json(&store.to_json());
        assert_eq!(round.hud_position, HudPosition::Notch);
        assert_eq!(round.hud_density, HudDensity::Compact);
        assert_eq!(round.capture_ui_style, CaptureUiStyle::FloatingStack);
        assert_eq!(round.pin_dock, PinDock::BottomRight);
        assert_eq!(round.pin_style, PinStyle::Framed);
        assert_eq!(round.sound_profile, SoundProfile::Thock);
        assert_eq!(round.theme, "clay");
        assert_eq!(round.font, FontPreset::SfMono);
        assert_eq!(round.auto_hide_secs, 10);
        assert!(!round.auto_copy);
        assert_eq!(round.retention_days, 30);
        assert_eq!(round.items.len(), 1);
        assert_eq!(round.items[0].tags, vec!["rail", "exec"]);
    }

    #[test]
    fn take_expired_prunes_only_old_items() {
        let mut store = StoreData { retention_days: 7, ..Default::default() };
        let now = 10_000_000u64;
        let mut old = store.add_item("old".into(), vec![], None, None, None, (0, 0), true);
        old.created_unix = now - 8 * 86_400;
        store.items[0] = old;

        let mut fresh = store.add_item("fresh".into(), vec![], None, None, None, (0, 0), true);
        fresh.created_unix = now - 2 * 86_400;
        store.items[0] = fresh;

        let expired = store.take_expired_at(now);
        assert_eq!(expired.len(), 1);
        assert_eq!(expired[0].blurb, "old");
        assert_eq!(store.items.len(), 1);
        assert_eq!(store.items[0].blurb, "fresh");
    }

    #[test]
    fn retention_zero_never_prunes() {
        let mut store = StoreData { retention_days: 0, ..Default::default() };
        let mut old = store.add_item("old".into(), vec![], None, None, None, (0, 0), true);
        old.created_unix = 1;
        store.items[0] = old;

        assert!(store.take_expired_at(999_999_999).is_empty());
        assert_eq!(store.items.len(), 1);
    }

    #[test]
    fn computes_macbook_notch_geometry_from_auxiliary_areas() {
        // 14-inch MacBook Pro (1512pt wide): left aux 660pt, right aux starts at 852pt => 192pt notch, 32pt tall.
        let geom = NotchGeometry::from_macos_areas(
            32.0,
            Some([0.0, 0.0, 660.0, 32.0]),
            Some([852.0, 0.0, 660.0, 32.0]),
        );
        assert!(geom.has_hardware_notch);
        assert_eq!(geom.width, 192.0);
        assert_eq!(geom.height, 32.0);

        // External display without a notch falls back cleanly.
        let fallback = NotchGeometry::from_macos_areas(0.0, None, None);
        assert!(!fallback.has_hardware_notch);
        assert_eq!(fallback.width, 192.0);
        assert_eq!(fallback.height, 32.0);
    }

    #[test]
    fn formats_shortcuts_and_roundtrips_keybinds() {
        assert_eq!(format_shortcut_keycaps("alt+shift+s"), "⌥⇧S");
        assert_eq!(format_shortcut_keycaps("super+shift+4"), "⇧⌘4");
        assert_eq!(format_shortcut_keycaps("ctrl+alt+space"), "⌃⌥Space");
        assert_eq!(format_shortcut_keycaps("n"), "N");

        let kb = Keybinds {
            capture: "super+shift+4".into(),
            hud_note: "c".into(),
            ..Default::default()
        };
        assert_eq!(Keybinds::from_json(&kb.to_json()), kb);
    }
}
