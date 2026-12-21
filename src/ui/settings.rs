//! Clean, minimalist Settings view for Blurb.

use rune::{Color, El, ScrollSpec, Tx, col, row, spacer, text};

use crate::store::{HudDensity, HudPosition, data_dir};
use crate::ui::InboxState;
use crate::ui::theme::{
    Palette, R_CARD, R_CTRL, SPRING_SNAPPY, ThemePreset, font_body_medium, font_label, font_meta,
    font_mono, font_small, font_title, h_seam, keycap,
};

fn section_label(title: &'static str, p: Palette) -> El {
    text(title).font(font_label()).color(p.text_secondary)
}

fn seg_option(
    key: &'static str,
    label: &'static str,
    active: bool,
    p: Palette,
    on_press: impl Fn(&mut InboxState) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .h(25.0)
        .px(11.0)
        .center()
        .radius(R_CTRL - 1.0)
        .fill(if active { p.panel } else { Color::TRANSPARENT })
        .hover(if active { p.panel } else { p.surface_hover })
        .border(1.0, if active { p.border_strong } else { Color::TRANSPARENT })
        .press_scale(0.97)
        .motion(SPRING_SNAPPY)
        .on_press(on_press)
        .child(
            text(label)
                .font(font_label())
                .color(if active { p.text } else { p.text_secondary }),
        )
}

fn setting_row(title: &'static str, desc: &'static str, control: El, p: Palette) -> El {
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
                .child(text(title).font(font_body_medium()).color(p.text))
                .child(text(desc).font(font_meta()).color(p.text_muted)),
        )
        .child(control)
}

fn shortcut_row(keys: &'static str, desc: &'static str, p: Palette) -> El {
    row()
        .w_full()
        .px(14.0)
        .py(9.0)
        .center_y()
        .justify_between()
        .child(text(desc).font(font_body_medium()).color(p.text_secondary))
        .child(keycap(keys, p))
}

pub fn settings_view(s: &InboxState, leading_inset: f32) -> El {
    let p = s.theme.palette();
    let left_pad = if leading_inset > 0.0 {
        leading_inset + 14.0
    } else {
        16.0
    };

    let header = row()
        .key("settings-header")
        .w_full()
        .h(46.0)
        .pl(left_pad)
        .pr(16.0)
        .center_y()
        .gap(10.0)
        .fill(p.panel)
        .window_drag()
        .child(
            row()
                .key("settings-back")
                .role("button")
                .h(26.0)
                .px(9.0)
                .center()
                .radius(R_CTRL)
                .hover(p.surface)
                .press_scale(0.97)
                .on_press(|s: &mut InboxState| s.show_settings = false)
                .child(text("← Back").font(font_label()).color(p.text_secondary)),
        )
        .child(text("Settings").font(font_title()).color(p.text))
        .child(spacer());

    // Appearance
    let theme_picker = row()
        .padding(2.0)
        .gap(2.0)
        .radius(R_CTRL)
        .fill(p.well)
        .border(1.0, p.border)
        .child(seg_option(
            "set-theme-raptor",
            "Dark",
            s.theme == ThemePreset::Raptor,
            p,
            |s| crate::ui::set_theme(s, ThemePreset::Raptor),
        ))
        .child(seg_option(
            "set-theme-stainless",
            "Light",
            s.theme == ThemePreset::Stainless,
            p,
            |s| crate::ui::set_theme(s, ThemePreset::Stainless),
        ));

    let appearance_card = col()
        .w_full()
        .radius(R_CARD)
        .fill(p.panel)
        .border(1.0, p.border)
        .child(setting_row(
            "Theme",
            "Switch between dark and light appearance",
            theme_picker,
            p,
        ));

    // HUD & Capture
    let pos_picker = row()
        .padding(2.0)
        .gap(2.0)
        .radius(R_CTRL)
        .fill(p.well)
        .border(1.0, p.border)
        .child(seg_option(
            "set-hud-bottom",
            "Bottom",
            s.hud_position == HudPosition::Bottom,
            p,
            |s| crate::ui::set_hud_position(s, HudPosition::Bottom),
        ))
        .child(seg_option(
            "set-hud-notch",
            "Top",
            s.hud_position == HudPosition::TopNotch,
            p,
            |s| crate::ui::set_hud_position(s, HudPosition::TopNotch),
        ));

    let density_picker = row()
        .padding(2.0)
        .gap(2.0)
        .radius(R_CTRL)
        .fill(p.well)
        .border(1.0, p.border)
        .child(seg_option(
            "set-hud-standard",
            "Standard",
            s.store.hud_density == HudDensity::Standard,
            p,
            |s| crate::ui::set_hud_density(s, HudDensity::Standard),
        ))
        .child(seg_option(
            "set-hud-compact",
            "Compact",
            s.store.hud_density == HudDensity::Compact,
            p,
            |s| crate::ui::set_hud_density(s, HudDensity::Compact),
        ));

    let delay_picker = row()
        .padding(2.0)
        .gap(2.0)
        .radius(R_CTRL)
        .fill(p.well)
        .border(1.0, p.border)
        .child(seg_option(
            "set-delay-5",
            "5s",
            s.store.auto_hide_secs == 5,
            p,
            |s| crate::ui::set_auto_hide_secs(s, 5),
        ))
        .child(seg_option(
            "set-delay-8",
            "8s",
            s.store.auto_hide_secs == 8,
            p,
            |s| crate::ui::set_auto_hide_secs(s, 8),
        ))
        .child(seg_option(
            "set-delay-15",
            "15s",
            s.store.auto_hide_secs == 15,
            p,
            |s| crate::ui::set_auto_hide_secs(s, 15),
        ));

    let auto_copy_on = s.store.auto_copy;
    let copy_toggle = row()
        .key("set-auto-copy")
        .role("switch")
        .checked(auto_copy_on)
        .h(26.0)
        .px(11.0)
        .center()
        .radius(R_CTRL)
        .fill(if auto_copy_on { p.accent } else { p.well })
        .hover(if auto_copy_on { p.accent.alpha(0.90) } else { p.surface_hover })
        .border(1.0, if auto_copy_on { p.accent } else { p.border_strong })
        .press_scale(0.97)
        .on_press(|s: &mut InboxState| crate::ui::toggle_auto_copy(s))
        .child(
            text(if auto_copy_on { "On" } else { "Off" })
                .font(font_label())
                .color(if auto_copy_on { Color::WHITE } else { p.text_secondary }),
        );

    let hud_card = col()
        .w_full()
        .radius(R_CARD)
        .fill(p.panel)
        .border(1.0, p.border)
        .child(setting_row(
            "HUD position",
            "Where the post-capture and quick-note bar appears",
            pos_picker,
            p,
        ))
        .child(h_seam(p))
        .child(setting_row(
            "Post-capture style",
            "Full action bar or a condensed single-line pill after capture",
            density_picker,
            p,
        ))
        .child(h_seam(p))
        .child(setting_row(
            "Auto-hide delay",
            "How long the HUD stays visible after a capture",
            delay_picker,
            p,
        ))
        .child(h_seam(p))
        .child(setting_row(
            "Copy to clipboard automatically",
            "Place each captured region straight onto your clipboard",
            copy_toggle,
            p,
        ));

    // Shortcuts
    let shortcuts_card = col()
        .w_full()
        .radius(R_CARD)
        .fill(p.panel)
        .border(1.0, p.border)
        .child(shortcut_row("⌥⇧S", "Capture screen region", p))
        .child(h_seam(p))
        .child(shortcut_row("N", "Attach note to latest capture & add to To-Dos", p))
        .child(h_seam(p))
        .child(shortcut_row("T", "Add latest capture to To-Dos", p))
        .child(h_seam(p))
        .child(shortcut_row("A", "Annotate or blur latest capture", p))
        .child(h_seam(p))
        .child(shortcut_row("⌥⇧N", "Quick note", p))
        .child(h_seam(p))
        .child(shortcut_row("⌥⇧T", "Toggle inbox window", p))
        .child(h_seam(p))
        .child(shortcut_row("⌘,", "Settings", p));

    // Storage & Integrations
    let done_count = s.store.done_count();
    let dir_str = data_dir().to_string_lossy().into_owned();
    let storage_card = col()
        .w_full()
        .radius(R_CARD)
        .fill(p.panel)
        .border(1.0, p.border)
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
                        .child(text("Local folder").font(font_body_medium()).color(p.text))
                        .child(text(dir_str).font(font_mono()).color(p.text_muted).truncate()),
                )
                .child(
                    row()
                        .key("clear-done")
                        .role("button")
                        .h(26.0)
                        .px(10.0)
                        .center()
                        .radius(R_CTRL)
                        .fill(p.surface)
                        .hover(p.surface_hover)
                        .border(1.0, p.border)
                        .press_scale(0.97)
                        .on_press(|s: &mut InboxState| crate::ui::clear_completed_items(s))
                        .child(
                            text(if done_count > 0 {
                                format!("Clear done ({done_count})")
                            } else {
                                "Clear done".into()
                            })
                            .font(font_label())
                            .color(p.text_secondary),
                        ),
                ),
        )
        .child(h_seam(p))
        .child(setting_row(
            "MCP integration",
            "Copy JSON config for connecting an AI agent",
            row()
                .key("copy-mcp-config")
                .role("button")
                .h(26.0)
                .px(10.0)
                .center()
                .radius(R_CTRL)
                .fill(p.surface)
                .hover(p.surface_hover)
                .border(1.0, p.border)
                .press_scale(0.97)
                .on_press(|s: &mut InboxState, tx: &mut Tx| crate::ui::copy_mcp_config(s, tx))
                .child(text("Copy JSON").font(font_label()).color(p.text)),
            p,
        ));

    let body = col()
        .key("settings-scroll")
        .w_full()
        .padding(18.0)
        .gap(16.0)
        .child(col().w_full().gap(6.0).child(section_label("Appearance", p)).child(appearance_card))
        .child(col().w_full().gap(6.0).child(section_label("HUD & Capture", p)).child(hud_card))
        .child(col().w_full().gap(6.0).child(section_label("Shortcuts", p)).child(shortcuts_card))
        .child(col().w_full().gap(6.0).child(section_label("Storage & Integrations", p)).child(storage_card));

    let mut root = col()
        .key("settings-root")
        .w_full()
        .h_full()
        .fill(p.bg)
        .child(header)
        .child(h_seam(p))
        .child(
            body.scroll(ScrollSpec { stick_bottom: false })
                .grow(1.0)
                .shrink()
                .min_h(0.0),
        );

    if let Some(msg) = &s.banner {
        root = root.child(h_seam(p)).child(
            row()
                .w_full()
                .px(16.0)
                .py(8.0)
                .center_y()
                .justify_between()
                .fill(p.panel)
                .child(text(msg.clone()).font(font_small()).color(p.text_secondary).truncate())
                .child(
                    row()
                        .key("dismiss-settings-banner")
                        .role("button")
                        .px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .hover(p.surface)
                        .on_press(|s: &mut InboxState| s.banner = None)
                        .child(text("×").font(font_label()).color(p.text_muted)),
                ),
        );
    }

    root
}
