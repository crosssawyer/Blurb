//! SnapNote Industrial Design System — inspired by Raptor 3 machined graphite,
//! Streamline Moderne brushed stainless steel, Starship ignition vermilion, and Hex.
//!
//! Ships two complete, live-switchable themes:
//! - `ThemePreset::Raptor`    — matte machined dark graphite + single vermilion signal accent
//! - `ThemePreset::Stainless` — brushed light aluminum + streamline diner vermilion trim

use rune::{Color, El, Shadow, Spring, TextStyle, color::hex, el, row, text};

static INTER_VARIABLE: &[u8] = include_bytes!("../../vendor/rune/themes/opencode/assets/fonts/InterVariable.ttf");
static IBM_PLEX_MONO_REG: &[u8] = include_bytes!("../../vendor/rune/themes/opencode/assets/fonts/IBMPlexMono-Regular.ttf");
static IBM_PLEX_MONO_MED: &[u8] = include_bytes!("../../vendor/rune/themes/opencode/assets/fonts/IBMPlexMono-Medium.ttf");

pub const FONTS: &[&[u8]] = &[INTER_VARIABLE, IBM_PLEX_MONO_REG, IBM_PLEX_MONO_MED];
pub const FAMILIES: (&str, &str) = ("Inter", "IBM Plex Mono");

/// Crisp, responsive hardware-like springs (tight bounce, zero mushiness).
pub const SPRING_NOTCH: Spring = Spring::new(0.32, 0.20);
pub const SPRING_SNAPPY: Spring = Spring::new(0.24, 0.14);
pub const SPRING_GENTLE: Spring = Spring::new(0.40, 0.12);

/// Boxy architectural corner radii.
pub const R_FRAME: f32 = 6.0;
pub const R_CARD: f32 = 4.0;
pub const R_CTRL: f32 = 3.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemePreset {
    #[default]
    Raptor,
    Stainless,
}

impl ThemePreset {
    pub fn toggle(self) -> Self {
        match self {
            Self::Raptor => Self::Stainless,
            Self::Stainless => Self::Raptor,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Raptor => "RAPTOR",
            Self::Stainless => "STAINLESS",
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            Self::Raptor => Palette {
                bg: h("#101113"),
                panel: h("#17191D"),
                panel_translucent: h("#15171B").alpha(0.94),
                well: h("#0B0C0E"),
                surface: h("#202329"),
                surface_hover: h("#2A2E36"),
                border: h("#2A2E36"),
                border_strong: h("#3D434F"),
                divider: h("#242830"),
                text: h("#ECEEF2"),
                text_secondary: h("#9298A5"),
                text_muted: h("#5C6270"),
                signal: h("#F0522D"),       // Starship ignition ember / diner vermilion
                sage: h("#4BA87D"),         // restrained telemetry green
                chrome: h("#C9CFD9"),       // brushed titanium silver
                amber: h("#E0A52B"),        // caution highlight
                shadow_contact: Color::BLACK.alpha(0.55),
                shadow_ambient: Color::BLACK.alpha(0.48),
            },
            Self::Stainless => Palette {
                bg: h("#E3E6EB"),           // brushed stainless aluminum deck
                panel: h("#F4F5F7"),        // machined satin metal pane
                panel_translucent: h("#F2F4F7").alpha(0.95),
                well: h("#D7DCE3"),         // recessed aluminum channel
                surface: h("#E8EBF0"),
                surface_hover: h("#DCE1E8"),
                border: h("#C3C9D2"),       // crisp sheet-metal seam
                border_strong: h("#9DA6B3"),
                divider: h("#CCD2DB"),
                text: h("#121418"),         // matte graphite ink
                text_secondary: h("#4C5361"),
                text_muted: h("#7A8291"),
                signal: h("#DF3B22"),       // streamline diner vermilion red
                sage: h("#25855A"),
                chrome: h("#4C5361"),
                amber: h("#C5840E"),
                shadow_contact: Color::BLACK.alpha(0.18),
                shadow_ambient: Color::BLACK.alpha(0.16),
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: Color,
    pub panel: Color,
    pub panel_translucent: Color,
    pub well: Color,
    pub surface: Color,
    pub surface_hover: Color,
    pub border: Color,
    pub border_strong: Color,
    pub divider: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub signal: Color,
    pub sage: Color,
    pub chrome: Color,
    pub amber: Color,
    pub shadow_contact: Color,
    pub shadow_ambient: Color,
}

fn h(code: &str) -> Color {
    hex(code).unwrap_or(Color::WHITE)
}

pub fn font_body() -> TextStyle {
    TextStyle::new(13.0, 460.0)
}

pub fn font_keycap() -> TextStyle {
    TextStyle::new(10.0, 620.0).tracking(0.3)
}

pub fn font_mono_brand() -> TextStyle {
    TextStyle::new(11.5, 650.0).mono().tracking(0.9)
}

pub fn font_mono_label() -> TextStyle {
    TextStyle::new(11.0, 600.0).mono().tracking(0.6).features("'tnum' 1")
}

pub fn font_mono_micro() -> TextStyle {
    TextStyle::new(10.0, 550.0).mono().tracking(0.5).features("'tnum' 1")
}

pub fn chassis_shadow_contact(p: Palette) -> Shadow {
    Shadow::core_animation(0.0, 1.0, 2.0, p.shadow_contact)
}

pub fn chassis_shadow_ambient(p: Palette) -> Shadow {
    Shadow::core_animation(0.0, 8.0, 22.0, p.shadow_ambient)
}

/// Boxy machined keyboard keycap chip (`⌥⇧S`, `N`, `A`, `↩`).
pub fn keycap(label: &str, p: Palette) -> El {
    row()
        .h(17.0)
        .px(5.0)
        .center()
        .radius(R_CTRL)
        .fill(p.well)
        .border(1.0, p.border_strong)
        .child(
            text(label)
                .font(font_keycap())
                .color(p.text_secondary),
        )
}

/// Precision square hardware LED (instead of a generic round dot).
pub fn status_led(color: Color, size: f32) -> El {
    el().size(size, size)
        .radius(1.5)
        .fill(color)
        .box_shadow(Shadow::core_animation(0.0, 0.0, 6.0, color.alpha(0.55)))
}

/// Crisp 1px vertical machined seam divider.
pub fn v_seam(p: Palette, h: f32) -> El {
    el().w(1.0).h(h).fill(p.divider)
}

/// Crisp 1px horizontal machined seam divider.
pub fn h_seam(p: Palette) -> El {
    el().w_full().h(1.0).fill(p.divider)
}
