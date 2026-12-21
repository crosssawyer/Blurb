//! Clean Industrial Settings panel inside SnapNote.
//!
//! Covers Appearance (`RAPTOR` / `STAINLESS`), HUD Placement (`BOTTOM` / `NOTCH`),
//! Auto-Dismiss Timing (`5S` / `8S` / `15S`), Auto-Copy toggle, Keyboard Shortcuts,
//! and one-click Agent MCP configuration copy.

use rune::{Color, El, ScrollSpec, TextStyle, Tx, col, el, row, spacer, text};

use crate::store::{HudPosition, data_dir};
use crate::ui::InboxState;
use crate::ui::theme::{
    Palette, R_CARD, R_CTRL, SPRING_SNAPPY, ThemePreset, font_body, font_mono_brand,
    font_mono_label, font_mono_micro, h_seam, keycap, status_led, v_seam,
};

fn section_header(num: &'static str, title: &'static str, p: Palette) -> El {
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(text(num).font(font_mono_micro()).color(p.signal))
        .child(text(title).font(font_mono_label()).color(p.text_secondary))
        .child(el().grow(1.0).h(1.0).fill(p.divider))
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
        .h(26.0)
        .px(11.0)
        .center()
        .radius(R_CTRL)
        .fill(if active { p.panel } else { Color::TRANSPARENT })
        .hover(if active { p.panel } else { p.surface_hover })
        .border(1.0, if active { p.border_strong } else { Color::TRANSPARENT })
        .press_scale(0.96)
        .motion(SPRING_SNAPPY)
        .on_press(on_press)
        .child(
            text(label)
                .font(font_mono_micro())
                .color(if active { p.text } else { p.text_muted }),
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
                .child(text(title).font(font_body()).color(p.text))
                .child(
                    text(desc)
                        .font(TextStyle::new(11.5, 440.0))
                        .color(p.text_muted),
                ),
        )
        .child(control)
}

fn shortcut_row(keys: &'static str, desc: &'static str, p: Palette) -> El {
    row()
        .w_full()
        .px(14.0)
        .py(8.0)
        .center_y()
        .justify_between()
        .child(text(desc).font(TextStyle::new(12.5, 450.0)).color(p.text_secondary))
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
                .fill(p.surface)
                .hover(p.surface_hover)
                .border(1.0, p.border_strong)
                .press_scale(0.96)
                .on_press(|s: &mut InboxState| s.show_settings = false)
                .child(text("← INBOX").font(font_mono_micro()).color(p.text)),
        )
        .child(v_seam(p, 16.0))
        .child(status_led(p.signal, 6.0))
        .child(text("SETTINGS").font(font_mono_brand()).color(p.text))
        .child(spacer())
        .child(text("ESC TO RETURN").font(font_mono_micro()).color(p.text_muted));

    // 01 // APPEARANCE
    let theme_picker = row()
        .padding(2.0)
        .gap(2.0)
        .radius(R_CARD)
        .fill(p.well)
        .border(1.0, p.border)
        .child(seg_option(
            "set-theme-raptor",
            "RAPTOR",
            s.theme == ThemePreset::Raptor,
            p,
            |s| crate::ui::set_theme(s, ThemePreset::Raptor),
        ))
        .child(seg_option(
            "set-theme-stainless",
            "STAINLESS",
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
            "Surface Theme",
            "Switch between matte dark graphite and brushed light stainless",
            theme_picker,
            p,
        ));

    // 02 // HUD & CAPTURE
    let pos_picker = row()
        .padding(2.0)
        .gap(2.0)
        .radius(R_CARD)
        .fill(p.well)
        .border(1.0, p.border)
        .child(seg_option(
            "set-hud-bottom",
            "BOTTOM CENTER",
            s.hud_position == HudPosition::Bottom,
            p,
            |s| crate::ui::set_hud_position(s, HudPosition::Bottom),
        ))
        .child(seg_option(
            "set-hud-notch",
            "TOP NOTCH",
            s.hud_position == HudPosition::TopNotch,
            p,
            |s| crate::ui::set_hud_position(s, HudPosition::TopNotch),
        ));

    let delay_picker = row()
        .padding(2.0)
        .gap(2.0)
        .radius(R_CARD)
        .fill(p.well)
        .border(1.0, p.border)
        .child(seg_option(
            "set-delay-5",
            "5S",
            s.store.auto_hide_secs == 5,
            p,
            |s| crate::ui::set_auto_hide_secs(s, 5),
        ))
        .child(seg_option(
            "set-delay-8",
            "8S",
            s.store.auto_hide_secs == 8,
            p,
            |s| crate::ui::set_auto_hide_secs(s, 8),
        ))
        .child(seg_option(
            "set-delay-15",
            "15S",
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
        .px(10.0)
        .gap(6.0)
        .center_y()
        .radius(R_CTRL)
        .fill(if auto_copy_on { p.signal.alpha(0.16) } else { p.well })
        .hover(if auto_copy_on { p.signal.alpha(0.24) } else { p.surface_hover })
        .border(1.0, if auto_copy_on { p.signal.alpha(0.65) } else { p.border_strong })
        .press_scale(0.96)
        .on_press(|s: &mut InboxState| crate::ui::toggle_auto_copy(s))
        .child(status_led(if auto_copy_on { p.signal } else { p.text_muted }, 5.0))
        .child(
            text(if auto_copy_on { "ENABLED" } else { "OFF" })
                .font(font_mono_micro())
                .color(if auto_copy_on { p.signal } else { p.text_muted }),
        );

    let hud_card = col()
        .w_full()
        .radius(R_CARD)
        .fill(p.panel)
        .border(1.0, p.border)
        .child(setting_row(
            "HUD Anchor",
            "Where the post-capture & quick-note HUD appears on hotkey",
            pos_picker,
            p,
        ))
        .child(h_seam(p))
        .child(setting_row(
            "Auto-Dismiss Timeout",
            "How long the post-capture HUD waits for N / A before fading out",
            delay_picker,
            p,
        ))
        .child(h_seam(p))
        .child(setting_row(
            "Immediate Clipboard Copy",
            "Copy every screen region straight to clipboard on release",
            copy_toggle,
            p,
        ));

    // 03 // SHORTCUTS
    let shortcuts_card = col()
        .w_full()
        .radius(R_CARD)
        .fill(p.panel)
        .border(1.0, p.border)
        .child(shortcut_row("⌥⇧S", "Capture screen region → clipboard + HUD", p))
        .child(h_seam(p))
        .child(shortcut_row("N", "Attach note blurb & add capture to To-Dos", p))
        .child(h_seam(p))
        .child(shortcut_row("T", "Add captured screenshot to To-Do list", p))
        .child(h_seam(p))
        .child(shortcut_row("A", "Open Annotation & Privacy Redact Studio", p))
        .child(h_seam(p))
        .child(shortcut_row("⌥⇧N", "Quick blurb note straight to To-Dos", p))
        .child(h_seam(p))
        .child(shortcut_row("⌥⇧T", "Toggle To-Do & Visual Captures Inbox", p))
        .child(h_seam(p))
        .child(shortcut_row("⌘,", "Open Settings", p));

    // 04 // AGENT & STORAGE
    let done_count = s.store.done_count();
    let dir_str = data_dir().to_string_lossy().into_owned();
    let agent_card = col()
        .w_full()
        .radius(R_CARD)
        .fill(p.panel)
        .border(1.0, p.border)
        .child(setting_row(
            "MCP Server Configuration",
            "Copy ready-to-paste JSON snippet for Antigravity, OpenCode, or Claude Code",
            row()
                .key("copy-mcp-config")
                .role("button")
                .h(26.0)
                .px(10.0)
                .center()
                .radius(R_CTRL)
                .fill(p.signal)
                .hover(p.signal.alpha(0.88))
                .press_scale(0.96)
                .on_press(|s: &mut InboxState, tx: &mut Tx| crate::ui::copy_mcp_config(s, tx))
                .child(text("COPY MCP JSON").font(font_mono_micro()).color(Color::WHITE)),
            p,
        ))
        .child(h_seam(p))
        .child(
            row()
                .w_full()
                .px(14.0)
                .py(10.0)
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
                        .child(text("Local Vault Path").font(font_body()).color(p.text))
                        .child(
                            text(dir_str)
                                .font(font_mono_micro())
                                .color(p.text_muted)
                                .truncate(),
                        ),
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
                        .border(1.0, p.border_strong)
                        .press_scale(0.96)
                        .on_press(|s: &mut InboxState| crate::ui::clear_completed_items(s))
                        .child(
                            text(format!("PRUNE DONE ({done_count:02})"))
                                .font(font_mono_micro())
                                .color(p.text_secondary),
                        ),
                ),
        );

    let body = col()
        .key("settings-scroll")
        .w_full()
        .padding(18.0)
        .gap(14.0)
        .child(section_header("01", "APPEARANCE", p))
        .child(appearance_card)
        .child(section_header("02", "HUD & CAPTURE", p))
        .child(hud_card)
        .child(section_header("03", "SHORTCUTS", p))
        .child(shortcuts_card)
        .child(section_header("04", "AGENT & STORAGE", p))
        .child(agent_card);

    let status_line = s
        .banner
        .as_deref()
        .unwrap_or("CHANGES SAVE AUTOMATICALLY TO ~/.local/share/snapnote/store.json");

    col()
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
        )
        .child(h_seam(p))
        .child(
            row()
                .w_full()
                .px(16.0)
                .py(8.0)
                .center_y()
                .gap(8.0)
                .fill(p.panel)
                .child(status_led(p.sage, 5.0))
                .child(
                    text(status_line)
                        .font(font_mono_micro())
                        .color(p.text_muted)
                        .truncate()
                        .grow(1.0),
                ),
        )
}
