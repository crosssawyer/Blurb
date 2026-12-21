//! Clean, tactile Settings view for Blurb.

use rune::{Color, El, ScrollSpec, Tx, col, el, row, text};

use crate::store::{FontPreset, HudDensity, HudPosition, data_dir};
use crate::ui::InboxState;
use crate::ui::theme::{
    Palette, R_CTRL, SPRING_SNAPPY, ThemePreset, TypeScale, button_contact_shadow, grain_overlay,
    h_seam, inset_recess, inset_top_light, keycap, style_card, style_primary_btn,
    style_tactile_btn,
};

fn section_label(title: &'static str, theme: ThemePreset, p: Palette, ty: TypeScale) -> El {
    let color = if theme == ThemePreset::MatteClay {
        p.header_text
    } else {
        p.text_secondary
    };
    text(title).font(ty.label).color(color)
}

fn seg_option(
    key: &'static str,
    label: &'static str,
    active: bool,
    p: Palette,
    ty: TypeScale,
    on_press: impl Fn(&mut InboxState) + 'static,
) -> El {
    let mut b = row()
        .key(key)
        .role("button")
        .label(label)
        .h(25.0)
        .px(10.0)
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

fn seg_group(e: El, p: Palette) -> El {
    e.padding(3.0)
        .gap(2.0)
        .radius(7.0)
        .continuous_corners()
        .fill(p.well)
        .box_shadow(inset_recess(p))
}

fn setting_row(title: &'static str, desc: &'static str, control: El, p: Palette, ty: TypeScale) -> El {
    row()
        .w_full()
        .px(14.0)
        .py(11.0)
        .gap(16.0)
        .center_y()
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .h_fit()
                .justify_center()
                .gap(2.0)
                .child(text(title).font(ty.body_medium).color(p.text))
                .child(text(desc).font(ty.meta).color(p.text_muted)),
        )
        .child(control)
}

fn shortcut_row(keys: &'static str, desc: &'static str, p: Palette, ty: TypeScale) -> El {
    row()
        .w_full()
        .px(14.0)
        .py(9.0)
        .center_y()
        .justify_between()
        .child(text(desc).font(ty.body_medium).color(p.text_secondary))
        .child(keycap(keys, p, ty))
}

pub fn settings_view(s: &InboxState, leading_inset: f32) -> El {
    let p = s.theme.palette();
    let ty = TypeScale::for_font(s.store.font);
    let left_pad = if leading_inset > 0.0 {
        leading_inset + 14.0
    } else {
        16.0
    };
    let side_w = (left_pad + 64.0).max(140.0);

    let header = row()
        .key("settings-header")
        .w_full()
        .h(46.0)
        .px(16.0)
        .center_y()
        .fill(p.header_bg)
        .window_drag()
        .child(
            row()
                .w(side_w)
                .pl(if leading_inset > 0.0 { leading_inset } else { 0.0 })
                .center_y()
                .child(
                    row()
                        .key("settings-back")
                        .role("button")
                        .h(26.0)
                        .px(9.0)
                        .center()
                        .radius(R_CTRL)
                        .continuous_corners()
                        .hover(if s.theme == ThemePreset::MatteClay {
                            Color::WHITE.alpha(0.14)
                        } else {
                            p.surface
                        })
                        .press_scale(0.97)
                        .on_press(|s: &mut InboxState| s.show_settings = false)
                        .child(text("← Back").font(ty.label).color(p.header_muted)),
                ),
        )
        .child(
            row()
                .grow(1.0)
                .center()
                .child(text("Settings").font(ty.title).color(p.header_text)),
        )
        .child(el().w(side_w).h(1.0));

    // Appearance (Theme + Font)
    let theme_picker = seg_group(
        row()
            .child(seg_option(
                "set-theme-charcoal",
                "Charcoal",
                s.theme == ThemePreset::Charcoal,
                p,
                ty,
                |s| crate::ui::set_theme(s, ThemePreset::Charcoal),
            ))
            .child(seg_option(
                "set-theme-stone",
                "Stone",
                s.theme == ThemePreset::Stone,
                p,
                ty,
                |s| crate::ui::set_theme(s, ThemePreset::Stone),
            ))
            .child(seg_option(
                "set-theme-clay",
                "Matte Clay",
                s.theme == ThemePreset::MatteClay,
                p,
                ty,
                |s| crate::ui::set_theme(s, ThemePreset::MatteClay),
            )),
        p,
    );

    let font_picker = seg_group(
        row()
            .child(seg_option(
                "set-font-sfmono",
                "SF Mono",
                s.store.font == FontPreset::SfMono,
                p,
                ty,
                |s| crate::ui::set_font(s, FontPreset::SfMono),
            ))
            .child(seg_option(
                "set-font-geist",
                "Geist",
                s.store.font == FontPreset::Geist,
                p,
                ty,
                |s| crate::ui::set_font(s, FontPreset::Geist),
            ))
            .child(seg_option(
                "set-font-geistmono",
                "Geist Mono",
                s.store.font == FontPreset::GeistMono,
                p,
                ty,
                |s| crate::ui::set_font(s, FontPreset::GeistMono),
            )),
        p,
    );

    let appearance_card = style_card(
        col()
            .w_full()
            .child(setting_row(
                "Theme",
                "Anodized matte surface finish",
                theme_picker,
                p,
                ty,
            ))
            .child(h_seam(p))
            .child(setting_row(
                "Font",
                "Switch live between SF Mono, Geist, and Geist Mono",
                font_picker,
                p,
                ty,
            )),
        p,
    );

    // HUD & Capture
    let pos_picker = seg_group(
        row()
            .child(seg_option(
                "set-hud-bottom",
                "Bottom",
                s.hud_position == HudPosition::Bottom,
                p,
                ty,
                |s| crate::ui::set_hud_position(s, HudPosition::Bottom),
            ))
            .child(seg_option(
                "set-hud-notch",
                "Top",
                s.hud_position == HudPosition::TopNotch,
                p,
                ty,
                |s| crate::ui::set_hud_position(s, HudPosition::TopNotch),
            )),
        p,
    );

    let density_picker = seg_group(
        row()
            .child(seg_option(
                "set-hud-standard",
                "Standard",
                s.store.hud_density == HudDensity::Standard,
                p,
                ty,
                |s| crate::ui::set_hud_density(s, HudDensity::Standard),
            ))
            .child(seg_option(
                "set-hud-compact",
                "Compact",
                s.store.hud_density == HudDensity::Compact,
                p,
                ty,
                |s| crate::ui::set_hud_density(s, HudDensity::Compact),
            )),
        p,
    );

    let delay_picker = seg_group(
        row()
            .child(seg_option(
                "set-delay-5",
                "5s",
                s.store.auto_hide_secs == 5,
                p,
                ty,
                |s| crate::ui::set_auto_hide_secs(s, 5),
            ))
            .child(seg_option(
                "set-delay-10",
                "10s",
                s.store.auto_hide_secs == 10,
                p,
                ty,
                |s| crate::ui::set_auto_hide_secs(s, 10),
            ))
            .child(seg_option(
                "set-delay-stay",
                "Stay",
                s.store.auto_hide_secs == 0,
                p,
                ty,
                |s| crate::ui::set_auto_hide_secs(s, 0),
            )),
        p,
    );

    let auto_copy_on = s.store.auto_copy;
    let copy_toggle_base = row()
        .key("set-auto-copy")
        .role("switch")
        .checked(auto_copy_on)
        .h(27.0)
        .px(12.0)
        .center()
        .press_scale(0.97)
        .on_press(|s: &mut InboxState| crate::ui::toggle_auto_copy(s))
        .child(
            text(if auto_copy_on { "On" } else { "Off" })
                .font(ty.label)
                .color(if auto_copy_on { p.primary_text } else { p.text_secondary }),
        );
    let copy_toggle = if auto_copy_on {
        style_primary_btn(copy_toggle_base, p)
    } else {
        style_tactile_btn(copy_toggle_base, p)
    };

    let hud_card = style_card(
        col()
            .w_full()
            .child(setting_row(
                "HUD position",
                "Where the post-capture and quick-note bar appears",
                pos_picker,
                p,
                ty,
            ))
            .child(h_seam(p))
            .child(setting_row(
                "Post-capture style",
                "Full action bar or a condensed single-line pill after capture",
                density_picker,
                p,
                ty,
            ))
            .child(h_seam(p))
            .child(setting_row(
                "Auto-hide delay",
                "How long the HUD stays visible after a capture",
                delay_picker,
                p,
                ty,
            ))
            .child(h_seam(p))
            .child(setting_row(
                "Copy to clipboard automatically",
                "Place each captured region straight onto your clipboard",
                copy_toggle,
                p,
                ty,
            )),
        p,
    );

    // Shortcuts
    let shortcuts_card = style_card(
        col()
            .w_full()
            .child(shortcut_row("⌥⇧S", "Capture screen region", p, ty))
            .child(h_seam(p))
            .child(shortcut_row("N", "Attach note to latest capture & add to To-Dos", p, ty))
            .child(h_seam(p))
            .child(shortcut_row("T", "Add latest capture to To-Dos", p, ty))
            .child(h_seam(p))
            .child(shortcut_row("A", "Annotate or blur latest capture", p, ty))
            .child(h_seam(p))
            .child(shortcut_row("⌥⇧N", "Quick note", p, ty))
            .child(h_seam(p))
            .child(shortcut_row("⌥⇧T", "Toggle inbox window", p, ty))
            .child(h_seam(p))
            .child(shortcut_row("⌘,", "Settings", p, ty)),
        p,
    );

    // Storage & Integrations
    let done_count = s.store.done_count();
    let dir_str = data_dir().to_string_lossy().into_owned();
    let storage_card = style_card(
        col()
            .w_full()
            .child(
                row()
                    .w_full()
                    .px(14.0)
                    .py(11.0)
                    .gap(12.0)
                    .center_y()
                    .child(
                        col()
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0)
                            .h_fit()
                            .justify_center()
                            .gap(2.0)
                            .child(text("Local folder").font(ty.body_medium).color(p.text))
                            .child(text(dir_str).font(ty.mono).color(p.text_muted).truncate()),
                    )
                    .child(style_tactile_btn(
                        row()
                            .key("clear-done")
                            .role("button")
                            .h(27.0)
                            .px(11.0)
                            .center()
                            .press_scale(0.97)
                            .on_press(|s: &mut InboxState| crate::ui::clear_completed_items(s))
                            .child(
                                text(if done_count > 0 {
                                    format!("Clear done ({done_count})")
                                } else {
                                    "Clear done".into()
                                })
                                .font(ty.label)
                                .color(p.text),
                            ),
                        p,
                    )),
            )
            .child(h_seam(p))
            .child(setting_row(
                "MCP integration",
                "Copy JSON config for connecting an AI agent",
                style_tactile_btn(
                    row()
                        .key("copy-mcp-config")
                        .role("button")
                        .h(27.0)
                        .px(11.0)
                        .center()
                        .press_scale(0.97)
                        .on_press(|s: &mut InboxState, tx: &mut Tx| {
                            crate::ui::copy_mcp_config(s, tx)
                        })
                        .child(text("Copy JSON").font(ty.label).color(p.text)),
                    p,
                ),
                p,
                ty,
            )),
        p,
    );

    let body = col()
        .key("settings-scroll")
        .w_full()
        .px(22.0)
        .py(18.0)
        .gap(16.0)
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(section_label("Appearance", s.theme, p, ty))
                .child(appearance_card),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(section_label("HUD & Capture", s.theme, p, ty))
                .child(hud_card),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(section_label("Shortcuts", s.theme, p, ty))
                .child(shortcuts_card),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(section_label("Storage & Integrations", s.theme, p, ty))
                .child(storage_card),
        );

    let mut content = col()
        .key("settings-root")
        .w_full()
        .h_full()
        .child(header)
        .child(
            el().w_full()
                .h(1.0)
                .fill(if s.theme == ThemePreset::MatteClay {
                    Color::WHITE.alpha(0.18)
                } else {
                    p.divider
                }),
        )
        .child(
            body.scroll(ScrollSpec { stick_bottom: false })
                .grow(1.0)
                .shrink()
                .min_h(0.0),
        );

    if let Some(msg) = &s.banner {
        content = content.child(h_seam(p)).child(
            row()
                .w_full()
                .px(16.0)
                .py(8.0)
                .center_y()
                .justify_between()
                .fill(p.panel_top)
                .child(text(msg.clone()).font(ty.small).color(p.text_secondary).truncate())
                .child(
                    row()
                        .key("dismiss-settings-banner")
                        .role("button")
                        .px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .hover(p.surface)
                        .on_press(|s: &mut InboxState| s.banner = None)
                        .child(text("×").font(ty.label).color(p.text_muted)),
                ),
        );
    }

    el().w_full()
        .h_full()
        .fill(p.bg_bot)
        .gradient(p.bg_top, p.bg_bot)
        .child(grain_overlay(p))
        .child(content)
}
