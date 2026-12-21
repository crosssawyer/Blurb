//! Minimalist design system for Blurb.
//!
//! Two quiet, high-craft themes (`Dark` graphite and `Light` neutral) with crisp
//! geometry, natural Inter typography, and a single restrained accent color.

use rune::{Color, El, Shadow, Spring, TextStyle, color::hex, el, row, text};

static INTER_VARIABLE: &[u8] =
    include_bytes!("../../vendor/rune/themes/opencode/assets/fonts/InterVariable.ttf");
static IBM_PLEX_MONO_REG: &[u8] =
    include_bytes!("../../vendor/rune/themes/opencode/assets/fonts/IBMPlexMono-Regular.ttf");
static IBM_PLEX_MONO_MED: &[u8] =
    include_bytes!("../../vendor/rune/themes/opencode/assets/fonts/IBMPlexMono-Medium.ttf");

pub const FONTS: &[&[u8]] = &[INTER_VARIABLE, IBM_PLEX_MONO_REG, IBM_PLEX_MONO_MED];
pub const FAMILIES: (&str, &str) = ("Inter", "IBM Plex Mono");

/// Snappy, quiet springs.
pub const SPRING_NOTCH: Spring = Spring::new(0.30, 0.22);
pub const SPRING_SNAPPY: Spring = Spring::new(0.22, 0.16);

/// Crisp, structured corner radii.
pub const R_FRAME: f32 = 8.0;
pub const R_CARD: f32 = 6.0;
pub const R_CTRL: f32 = 5.0;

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
            Self::Raptor => "Dark",
            Self::Stainless => "Light",
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            Self::Raptor => Palette {
                bg: h("#111214"),
                panel: h("#181A1E"),
                panel_translucent: h("#16181C").alpha(0.94),
                well: h("#0E0F11"),
                surface: h("#202329"),
                surface_hover: h("#282C34"),
                border: h("#262930"),
                border_strong: h("#363B45"),
                divider: h("#22252C"),
                text: h("#ECEEF2"),
                text_secondary: h("#989EA9"),
                text_muted: h("#646A75"),
                accent: h("#E54D2E"),
                sage: h("#3EA372"),
                amber: h("#DBA12A"),
                shadow_contact: Color::BLACK.alpha(0.45),
                shadow_ambient: Color::BLACK.alpha(0.38),
            },
            Self::Stainless => Palette {
                bg: h("#F4F5F7"),
                panel: h("#FFFFFF"),
                panel_translucent: h("#FFFFFF").alpha(0.95),
                well: h("#ECEEF2"),
                surface: h("#F1F3F6"),
                surface_hover: h("#E6E9EE"),
                border: h("#E1E4EA"),
                border_strong: h("#CFD4DD"),
                divider: h("#E7E9EF"),
                text: h("#141518"),
                text_secondary: h("#575D68"),
                text_muted: h("#888E99"),
                accent: h("#D93B20"),
                sage: h("#25855A"),
                amber: h("#C5840E"),
                shadow_contact: Color::BLACK.alpha(0.10),
                shadow_ambient: Color::BLACK.alpha(0.12),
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
    pub accent: Color,
    pub sage: Color,
    pub amber: Color,
    pub shadow_contact: Color,
    pub shadow_ambient: Color,
}

fn h(code: &str) -> Color {
    hex(code).unwrap_or(Color::WHITE)
}

pub fn font_title() -> TextStyle {
    TextStyle::new(13.5, 600.0)
}

pub fn font_body() -> TextStyle {
    TextStyle::new(13.0, 450.0)
}

pub fn font_body_medium() -> TextStyle {
    TextStyle::new(13.0, 520.0)
}

pub fn font_label() -> TextStyle {
    TextStyle::new(12.0, 520.0)
}

pub fn font_meta() -> TextStyle {
    TextStyle::new(11.5, 440.0)
}

pub fn font_small() -> TextStyle {
    TextStyle::new(11.0, 500.0)
}

pub fn font_mono() -> TextStyle {
    TextStyle::new(11.0, 480.0).mono().features("'tnum' 1")
}

pub fn chassis_shadow_contact(p: Palette) -> Shadow {
    Shadow::core_animation(0.0, 1.0, 3.0, p.shadow_contact)
}

pub fn chassis_shadow_ambient(p: Palette) -> Shadow {
    Shadow::core_animation(0.0, 10.0, 26.0, p.shadow_ambient)
}

/// Subtle keyboard keycap used sparingly (Settings shortcuts & compact HUD hints).
pub fn keycap(label: &str, p: Palette) -> El {
    row()
        .h(19.0)
        .px(6.0)
        .center()
        .radius(4.0)
        .fill(p.well)
        .border(1.0, p.border)
        .child(text(label).font(font_mono()).color(p.text_secondary))
}

pub fn v_seam(p: Palette, h: f32) -> El {
    el().w(1.0).h(h).fill(p.divider)
}

pub fn h_seam(p: Palette) -> El {
    el().w_full().h(1.0).fill(p.divider)
}
