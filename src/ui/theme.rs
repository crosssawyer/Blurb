//! Tactile matte hardware design system for Blurb.
//!
//! Three live-switchable themes built with Rune physical surface primitives:
//! - `ThemePreset::Charcoal`  — bead-blasted dark graphite + muted matte orange keys (default)
//! - `ThemePreset::Stone`     — bead-blasted neutral light gray + muted matte orange keys
//! - `ThemePreset::MatteClay` — powder-coated matte orange shell + warm bone cards + deep pine-slate keys

use std::sync::OnceLock;

use rune::{
    Color, El, Family, Pixels, Shadow, Spring, SurfaceFit, TextStyle, color::hex, el, row, text,
};

use crate::model::FontPreset;
use crate::ui::icons::icon_close;

static GEIST_VARIABLE: &[u8] =
    include_bytes!("../../vendor/rune/www/public/fonts/geist.ttf");
static GEIST_MONO_VARIABLE: &[u8] =
    include_bytes!("../../vendor/rune/www/public/fonts/geist-mono.ttf");

pub const APP_VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

pub const FONTS: &[&[u8]] = &[GEIST_VARIABLE, GEIST_MONO_VARIABLE];
pub const FAMILIES: (&str, &str) = ("Geist", "Geist Mono");

/// Snappy, quiet springs.
pub const SPRING_NOTCH: Spring = Spring::new(0.30, 0.22);
pub const SPRING_SNAPPY: Spring = Spring::new(0.22, 0.16);

/// Crisp superellipse corner radii (paired with `.continuous_corners()`).
pub const R_FRAME: f32 = 10.0;
pub const R_CARD: f32 = 8.0;
pub const R_CTRL: f32 = 6.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemePreset {
    #[default]
    Charcoal,
    Stone,
    MatteClay,
}

impl ThemePreset {
    pub fn next(self) -> Self {
        match self {
            Self::Charcoal => Self::Stone,
            Self::Stone => Self::MatteClay,
            Self::MatteClay => Self::Charcoal,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Charcoal => "charcoal",
            Self::Stone => "stone",
            Self::MatteClay => "clay",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "stone" | "stainless" | "light" => Self::Stone,
            "clay" | "matte_clay" | "orange" => Self::MatteClay,
            _ => Self::Charcoal,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Charcoal => "Charcoal",
            Self::Stone => "Stone",
            Self::MatteClay => "Matte Clay",
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            // Option B — Bead-blasted anodized dark graphite + muted matte orange keys
            Self::Charcoal => Palette {
                bg_top: h("#171718"),
                bg_bot: h("#121213"),
                header_bg: h("#1B1B1D"),
                header_text: h("#EFECE8"),
                header_muted: h("#888580"),
                panel_top: h("#202022"),
                panel_bot: h("#1B1B1D"),
                panel_translucent: h("#1C1C1E").alpha(0.94),
                well: h("#121214"),
                surface: h("#262629"),
                surface_hover: h("#2E2E32"),
                btn_top: h("#2A2A2D"),
                btn_bot: h("#222225"),
                primary_top: h("#CE6A3E"),
                primary_bot: h("#B8582E"),
                primary_text: h("#FAF6F2"),
                border: h("#2B2B2F"),
                border_strong: h("#3B3B41"),
                border_top: Color::WHITE.alpha(0.11),
                border_bot: Color::BLACK.alpha(0.45),
                divider: h("#28282C"),
                inset_light: Color::WHITE.alpha(0.08),
                inset_dark: Color::BLACK.alpha(0.36),
                text: h("#EFECE8"),
                text_secondary: h("#9D9994"),
                text_muted: h("#686561"),
                accent: h("#C9653A"),
                check_fill: h("#C9653A"),
                check_ink: h("#FAF6F2"),
                amber: h("#DBA12A"),
                shadow_contact: Color::BLACK.alpha(0.42),
                shadow_ambient: Color::BLACK.alpha(0.36),
                grain_light: true,
                grain_alpha: 11,
            },
            // Neutral bead-blasted light gray aluminum + muted matte orange keys
            Self::Stone => Palette {
                bg_top: h("#E7E6E3"),
                bg_bot: h("#DFDED9"),
                header_bg: h("#F1F0EC"),
                header_text: h("#1A1918"),
                header_muted: h("#74716B"),
                panel_top: h("#F7F6F3"),
                panel_bot: h("#F0EFEA"),
                panel_translucent: h("#F5F4F0").alpha(0.95),
                well: h("#DDDCD6"),
                surface: h("#ECEBE6"),
                surface_hover: h("#E3E1DB"),
                btn_top: h("#F6F5F1"),
                btn_bot: h("#E8E6E0"),
                primary_top: h("#C86238"),
                primary_bot: h("#B2512A"),
                primary_text: h("#FAF7F2"),
                border: h("#D5D3CC"),
                border_strong: h("#C0BDB4"),
                border_top: Color::WHITE.alpha(0.86),
                border_bot: Color::BLACK.alpha(0.13),
                divider: h("#DFDDD6"),
                inset_light: Color::WHITE.alpha(0.86),
                inset_dark: Color::BLACK.alpha(0.08),
                text: h("#1B1A18"),
                text_secondary: h("#5A5751"),
                text_muted: h("#87837B"),
                accent: h("#C45D34"),
                check_fill: h("#C45D34"),
                check_ink: h("#FAF7F2"),
                amber: h("#C5840E"),
                shadow_contact: Color::BLACK.alpha(0.10),
                shadow_ambient: Color::BLACK.alpha(0.12),
                grain_light: false,
                grain_alpha: 10,
            },
            // Option A (refined) — Powder-coated matte orange shell + warm bone cards + deep forest-slate accents
            Self::MatteClay => Palette {
                bg_top: h("#CC6C44"),
                bg_bot: h("#BC5D36"),
                header_bg: h("#C76740"),
                header_text: h("#FAF5EE"),
                header_muted: h("#FAF5EE").alpha(0.76),
                panel_top: h("#F7F2EA"),
                panel_bot: h("#EFE8DC"),
                panel_translucent: h("#F5EFE6").alpha(0.96),
                well: h("#E3DACB"),
                surface: h("#EDE5D8"),
                surface_hover: h("#E4DACB"),
                btn_top: h("#F2EBE0"),
                btn_bot: h("#E5DCCD"),
                // Deep anodized forest-slate primary key — harmonizes richly with warm matte terracotta
                primary_top: h("#243935"),
                primary_bot: h("#1A2B28"),
                primary_text: h("#F7F2EA"),
                border: h("#DDD3C3"),
                border_strong: h("#C7B9A4"),
                border_top: Color::WHITE.alpha(0.65),
                border_bot: Color::BLACK.alpha(0.15),
                divider: h("#E0D6C6"),
                inset_light: Color::WHITE.alpha(0.78),
                inset_dark: Color::BLACK.alpha(0.11),
                text: h("#1E1B18"),
                text_secondary: h("#575047"),
                text_muted: h("#887E72"),
                accent: h("#284640"),
                check_fill: h("#2B5048"),
                check_ink: h("#FAF5EE"),
                amber: h("#C98A22"),
                shadow_contact: Color::BLACK.alpha(0.18),
                shadow_ambient: Color::BLACK.alpha(0.22),
                grain_light: false,
                grain_alpha: 14,
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg_top: Color,
    pub bg_bot: Color,
    pub header_bg: Color,
    pub header_text: Color,
    pub header_muted: Color,
    pub panel_top: Color,
    pub panel_bot: Color,
    pub panel_translucent: Color,
    pub well: Color,
    pub surface: Color,
    pub surface_hover: Color,
    pub btn_top: Color,
    pub btn_bot: Color,
    pub primary_top: Color,
    pub primary_bot: Color,
    pub primary_text: Color,
    pub border: Color,
    pub border_strong: Color,
    pub border_top: Color,
    pub border_bot: Color,
    pub divider: Color,
    pub inset_light: Color,
    pub inset_dark: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub check_fill: Color,
    pub check_ink: Color,
    pub amber: Color,
    pub shadow_contact: Color,
    pub shadow_ambient: Color,
    pub grain_light: bool,
    pub grain_alpha: u8,
}

fn h(code: &str) -> Color {
    hex(code).unwrap_or(Color::WHITE)
}

/// Resolved typography scale for the active `FontPreset`.
///
/// Monospace presets (`SF Mono`, `Geist Mono`) step down slightly in point size
/// so labels, buttons, and rows stay optically balanced without cramping.
#[derive(Clone, Copy, Debug)]
pub struct TypeScale {
    pub title: TextStyle,
    pub body: TextStyle,
    pub body_medium: TextStyle,
    pub label: TextStyle,
    pub meta: TextStyle,
    pub small: TextStyle,
    pub mono: TextStyle,
}

impl TypeScale {
    pub fn for_font(preset: FontPreset) -> Self {
        match preset {
            // Paired: Geist clean Swiss sans for UI & blurbs + SF Mono for metadata, dims, tags, keycaps
            FontPreset::GeistSf => Self {
                title: TextStyle::new(13.5, 600.0).family(Family::Sans).tracking(-0.2),
                body: TextStyle::new(13.0, 450.0).family(Family::Sans),
                body_medium: TextStyle::new(13.0, 520.0).family(Family::Sans),
                label: TextStyle::new(12.0, 520.0).family(Family::Sans),
                meta: TextStyle::new(10.5, 450.0).family(Family::SystemMono),
                small: TextStyle::new(10.5, 520.0).family(Family::SystemMono),
                mono: TextStyle::new(10.5, 480.0)
                    .family(Family::SystemMono)
                    .features("'tnum' 1"),
            },
            FontPreset::SfMono => Self {
                title: TextStyle::new(12.5, 600.0).family(Family::SystemMono).tracking(-0.2),
                body: TextStyle::new(12.0, 450.0).family(Family::SystemMono).tracking(-0.1),
                body_medium: TextStyle::new(12.0, 540.0).family(Family::SystemMono).tracking(-0.15),
                label: TextStyle::new(11.5, 520.0).family(Family::SystemMono).tracking(-0.1),
                meta: TextStyle::new(10.5, 440.0).family(Family::SystemMono),
                small: TextStyle::new(10.5, 520.0).family(Family::SystemMono),
                mono: TextStyle::new(10.5, 480.0)
                    .family(Family::SystemMono)
                    .features("'tnum' 1"),
            },
            FontPreset::Geist => Self {
                title: TextStyle::new(13.5, 600.0).family(Family::Sans).tracking(-0.2),
                body: TextStyle::new(13.0, 450.0).family(Family::Sans),
                body_medium: TextStyle::new(13.0, 520.0).family(Family::Sans),
                label: TextStyle::new(12.0, 520.0).family(Family::Sans),
                meta: TextStyle::new(11.5, 440.0).family(Family::Sans),
                small: TextStyle::new(11.0, 520.0).family(Family::Sans),
                mono: TextStyle::new(11.0, 480.0)
                    .family(Family::Mono)
                    .features("'tnum' 1"),
            },
            FontPreset::GeistMono => Self {
                title: TextStyle::new(12.5, 600.0).family(Family::Mono).tracking(-0.2),
                body: TextStyle::new(12.0, 450.0).family(Family::Mono).tracking(-0.1),
                body_medium: TextStyle::new(12.0, 540.0).family(Family::Mono).tracking(-0.15),
                label: TextStyle::new(11.5, 520.0).family(Family::Mono).tracking(-0.1),
                meta: TextStyle::new(10.5, 440.0).family(Family::Mono),
                small: TextStyle::new(10.5, 520.0).family(Family::Mono),
                mono: TextStyle::new(10.5, 480.0)
                    .family(Family::Mono)
                    .features("'tnum' 1"),
            },
        }
    }
}

pub fn font_label_default() -> TextStyle {
    TypeScale::for_font(FontPreset::GeistSf).label
}

pub fn font_mono_default() -> TextStyle {
    TypeScale::for_font(FontPreset::GeistSf).mono
}

/// Crisp 1:1 bead-blasted anodized matte micro-grain texture (cached once per polarity).
pub fn grain_overlay(p: Palette) -> El {
    static LIGHT_GRAIN: OnceLock<Pixels> = OnceLock::new();
    static DARK_GRAIN: OnceLock<Pixels> = OnceLock::new();
    static CLAY_GRAIN: OnceLock<Pixels> = OnceLock::new();

    let px = if p.grain_light {
        LIGHT_GRAIN.get_or_init(|| build_grain(true, 11))
    } else if p.grain_alpha >= 13 {
        CLAY_GRAIN.get_or_init(|| build_grain(false, 14))
    } else {
        DARK_GRAIN.get_or_init(|| build_grain(false, 10))
    };

    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .pixels_fit(px, SurfaceFit::Fill)
}

fn build_grain(light: bool, alpha: u8) -> Pixels {
    const W: u32 = 720;
    const H: u32 = 540;
    let mut data = vec![0u8; (W * H * 4) as usize];
    let mut seed: u32 = 0x9E37_79B9;
    for i in 0..(W * H) as usize {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let v = (seed & 0xFF) as u8;
        let tone = if light {
            if v > 128 { 255 } else { 0 }
        } else if v > 128 {
            255
        } else {
            24
        };
        let a = (((seed >> 8) & 0xFF) as u16 * u16::from(alpha) / 255) as u8;
        let o = i * 4;
        data[o] = tone;
        data[o + 1] = tone;
        data[o + 2] = tone;
        data[o + 3] = a;
    }
    let px = Pixels::new();
    px.set(W, H, data);
    px
}

pub fn inset_top_light(p: Palette) -> Shadow {
    Shadow {
        x: 0.0,
        y: 1.0,
        blur: 0.0,
        spread: 0.0,
        color: p.inset_light,
        inset: true,
    }
}

pub fn inset_recess(p: Palette) -> Shadow {
    Shadow {
        x: 0.0,
        y: 1.0,
        blur: 2.0,
        spread: 0.0,
        color: p.inset_dark,
        inset: true,
    }
}

pub fn button_contact_shadow(p: Palette) -> Shadow {
    Shadow {
        x: 0.0,
        y: 1.0,
        blur: 2.0,
        spread: 0.0,
        color: p.shadow_contact,
        inset: false,
    }
}

pub fn card_elevation_shadow(p: Palette) -> Shadow {
    Shadow {
        x: 0.0,
        y: 4.0,
        blur: 14.0,
        spread: 0.0,
        color: p.shadow_ambient,
        inset: false,
    }
}

pub fn chassis_shadow_contact(p: Palette) -> Shadow {
    Shadow::core_animation(0.0, 1.0, 3.0, p.shadow_contact)
}

pub fn chassis_shadow_ambient(p: Palette) -> Shadow {
    Shadow::core_animation(0.0, 10.0, 26.0, p.shadow_ambient)
}

/// Applies raised matte hardware styling (gradient + top-lit border + inset specular lip + contact shadow).
pub fn style_primary_btn(e: El, p: Palette) -> El {
    e.radius(R_CTRL)
        .continuous_corners()
        .fill(p.primary_bot)
        .gradient(p.primary_top, p.primary_bot)
        .hover_brightness(1.07)
        .border_gradient(1.0, Color::WHITE.alpha(0.18), Color::BLACK.alpha(0.32))
        .box_shadow(Shadow {
            x: 0.0,
            y: 1.0,
            blur: 0.0,
            spread: 0.0,
            color: Color::WHITE.alpha(0.16),
            inset: true,
        })
        .box_shadow(button_contact_shadow(p))
}

/// Applies raised monochrome machined key styling.
pub fn style_tactile_btn(e: El, p: Palette) -> El {
    e.radius(R_CTRL)
        .continuous_corners()
        .fill(p.btn_bot)
        .gradient(p.btn_top, p.btn_bot)
        .hover_brightness(1.05)
        .border_gradient(1.0, p.border_top, p.border_bot)
        .box_shadow(inset_top_light(p))
        .box_shadow(button_contact_shadow(p))
}

/// Applies raised card container styling (overhead light falloff + machined rim + soft shadow).
pub fn style_card(e: El, p: Palette) -> El {
    e.radius(R_CARD)
        .continuous_corners()
        .clip_rounded(R_CARD)
        .fill(p.panel_bot)
        .gradient(p.panel_top, p.panel_bot)
        .border_gradient(1.0, p.border_top, p.border_bot)
        .box_shadow(inset_top_light(p))
        .box_shadow(card_elevation_shadow(p))
}

/// Subtle keyboard keycap used sparingly in Settings shortcuts.
pub fn keycap(label: &str, p: Palette, ty: TypeScale) -> El {
    row()
        .h(20.0)
        .px(6.0)
        .center()
        .radius(4.5)
        .continuous_corners()
        .fill(p.well)
        .border(1.0, p.border)
        .child(text(label).font(ty.mono).color(p.text_secondary))
}

pub fn v_seam(p: Palette, h: f32) -> El {
    el().w(1.0).h(h).fill(p.divider)
}

pub fn h_seam(p: Palette) -> El {
    el().w_full().h(1.0).fill(p.divider)
}

/// Header hairline tuned for both Matte Clay (subtle light rim) and neutral themes.
pub fn header_divider(theme: ThemePreset, p: Palette) -> El {
    el().w_full().h(1.0).fill(if theme == ThemePreset::MatteClay {
        Color::WHITE.alpha(0.18)
    } else {
        p.divider
    })
}

/// Recessed well container for segmented controls (Settings pickers & Annotation toolbar).
pub fn seg_group(e: El, p: Palette) -> El {
    e.padding(3.0)
        .gap(2.0)
        .radius(7.0)
        .continuous_corners()
        .fill(p.well)
        .box_shadow(inset_recess(p))
}

/// Tactile segmented control option shared by Settings and Annotate views.
pub fn seg_button<S: 'static>(
    key: &'static str,
    label: &'static str,
    active: bool,
    px_pad: f32,
    p: Palette,
    ty: TypeScale,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let mut b = row()
        .key(key)
        .role("button")
        .label(label)
        .h(25.0)
        .px(px_pad)
        .center()
        .radius(5.0)
        .continuous_corners()
        .press_scale(0.97)
        .motion(SPRING_SNAPPY)
        .on_press(on_press);
    if active {
        b = b
            .fill(p.panel_bot)
            .gradient(p.panel_top, p.panel_bot)
            .border_gradient(1.0, p.border_top, p.border_bot)
            .box_shadow(inset_top_light(p))
            .box_shadow(button_contact_shadow(p));
    } else {
        b = b.fill(Color::TRANSPARENT).hover(p.surface_hover);
    }
    b.child(
        text(label)
            .font(ty.label)
            .color(if active { p.text } else { p.text_secondary }),
    )
}

/// Dismissible bottom status banner shared by Inbox and Settings.
pub fn banner_bar<S: 'static>(
    dismiss_key: &'static str,
    px_pad: f32,
    msg: &str,
    p: Palette,
    ty: TypeScale,
    on_dismiss: impl Fn(&mut S) + 'static,
) -> El {
    row()
        .w_full()
        .px(px_pad)
        .py(8.0)
        .center_y()
        .justify_between()
        .fill(p.panel_top)
        .child(
            text(msg.to_owned())
                .font(ty.small)
                .color(p.text_secondary)
                .truncate(),
        )
        .child(
            row()
                .key(dismiss_key)
                .role("button")
                .size(22.0, 22.0)
                .center()
                .radius(4.0)
                .hover(p.surface)
                .on_press(on_dismiss)
                .child(icon_close(11.0, p.text_muted)),
        )
}
