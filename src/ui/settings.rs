//! Native two-column Sidebar Settings view for Blurb.

use rune::{Color, El, ScrollSpec, Tx, col, el, row, spacer, text};

use crate::store::{
    FontPreset, HudDensity, HudPosition, data_dir, format_bytes, open_data_dir, storage_stats,
};
use crate::ui::InboxState;
use crate::ui::theme::{
    Palette, R_CARD, R_CTRL, SPRING_SNAPPY, ThemePreset, TypeScale, button_contact_shadow,
    grain_overlay, h_seam, inset_recess, inset_top_light, keycap, style_card, style_primary_btn,
    style_tactile_btn,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    General,
    Appearance,
    Storage,
    Shortcuts,
    Integrations,
}

impl SettingsTab {
    pub const ALL: [Self; 5] = [
        Self::General,
        Self::Appearance,
        Self::Storage,
        Self::Shortcuts,
        Self::Integrations,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Storage => "Storage",
            Self::Shortcuts => "Shortcuts",
            Self::Integrations => "Integrations",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::General => "Capture bar behavior and clipboard defaults",
            Self::Appearance => "Surface finish and typography",
            Self::Storage => "Local folder location and automatic cleanup",
            Self::Shortcuts => "Global and post-capture keyboard shortcuts",
            Self::Integrations => "Connect local AI agents via MCP",
        }
    }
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

fn setting_row(
    title: &'static str,
    desc: &'static str,
    control: El,
    p: Palette,
    ty: TypeScale,
) -> El {
    row()
        .w_full()
        .px(15.0)
        .py(12.0)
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
                .child(text(desc).font(ty.meta).color(p.text_muted).wrap().w_full()),
        )
        .child(control)
}

fn shortcut_row(keys: &'static str, desc: &'static str, p: Palette, ty: TypeScale) -> El {
    row()
        .w_full()
        .px(15.0)
        .py(10.0)
        .center_y()
        .justify_between()
        .child(text(desc).font(ty.body_medium).color(p.text_secondary))
        .child(keycap(keys, p, ty))
}

fn theme_swatch_card(
    key: &'static str,
    preset: ThemePreset,
    active: bool,
    p: Palette,
    ty: TypeScale,
) -> El {
    let sp = preset.palette();
    let preview = col()
        .w_full()
        .h(52.0)
        .padding(7.0)
        .gap(5.0)
        .radius(5.5)
        .continuous_corners()
        .clip_rounded(5.5)
        .fill(sp.bg_bot)
        .gradient(sp.bg_top, sp.bg_bot)
        .border(1.0, sp.border_strong)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    el().size(28.0, 5.0)
                        .radius(2.5)
                        .fill(sp.header_text.alpha(0.75)),
                )
                .child(
                    el().size(18.0, 8.0)
                        .radius(2.5)
                        .fill(sp.primary_top),
                ),
        )
        .child(
            col()
                .w_full()
                .grow(1.0)
                .padding(5.0)
                .gap(3.0)
                .radius(4.0)
                .fill(sp.panel_top)
                .border(1.0, sp.border)
                .child(el().w(44.0).h(4.0).radius(2.0).fill(sp.text.alpha(0.65)))
                .child(el().w(28.0).h(3.0).radius(1.5).fill(sp.text_muted.alpha(0.55))),
        );

    let mut card = col()
        .key(key)
        .role("button")
        .label(preset.label())
        .grow(1.0)
        .padding(8.0)
        .gap(7.0)
        .items_center()
        .radius(R_CARD)
        .continuous_corners()
        .press_scale(0.98)
        .motion(SPRING_SNAPPY)
        .on_press(move |s: &mut InboxState| crate::ui::set_theme(s, preset));

    if active {
        card = card
            .fill(p.panel_bot)
            .gradient(p.panel_top, p.panel_bot)
            .border(1.5, p.accent)
            .box_shadow(inset_top_light(p))
            .box_shadow(button_contact_shadow(p));
    } else {
        card = card
            .fill(p.panel_bot)
            .gradient(p.panel_top, p.panel_bot)
            .hover(p.surface)
            .border_gradient(1.0, p.border_top, p.border_bot)
            .box_shadow(inset_top_light(p));
    }

    card.child(preview).child(
        text(preset.label())
            .font(ty.label)
            .color(if active { p.text } else { p.text_secondary }),
    )
}

fn font_option_card(
    key: &'static str,
    preset: FontPreset,
    detail: &'static str,
    active: bool,
    p: Palette,
) -> El {
    let preview_ty = TypeScale::for_font(preset);
    let mut card = col()
        .key(key)
        .role("button")
        .label(preset.label())
        .grow(1.0)
        .px(12.0)
        .py(10.0)
        .gap(3.0)
        .radius(R_CTRL + 1.0)
        .continuous_corners()
        .press_scale(0.98)
        .motion(SPRING_SNAPPY)
        .on_press(move |s: &mut InboxState| crate::ui::set_font(s, preset));

    if active {
        card = card
            .fill(p.panel_bot)
            .gradient(p.panel_top, p.panel_bot)
            .border(1.5, p.accent)
            .box_shadow(inset_top_light(p))
            .box_shadow(button_contact_shadow(p));
    } else {
        card = card
            .fill(p.surface)
            .hover(p.surface_hover)
            .border(1.0, p.border);
    }

    card.child(
        text(preset.label())
            .font(preview_ty.body_medium)
            .color(if active { p.text } else { p.text_secondary }),
    )
    .child(text(detail).font(preview_ty.meta).color(p.text_muted))
}

fn general_pane(s: &InboxState, p: Palette, ty: TypeScale) -> El {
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

    style_card(
        col()
            .w_full()
            .child(setting_row(
                "HUD position",
                "Where the capture bar appears",
                pos_picker,
                p,
                ty,
            ))
            .child(h_seam(p))
            .child(setting_row(
                "Post-capture style",
                "Full card or condensed single-line pill",
                density_picker,
                p,
                ty,
            ))
            .child(h_seam(p))
            .child(setting_row(
                "Auto-hide delay",
                "Pauses while hovering; hides after timeout",
                delay_picker,
                p,
                ty,
            ))
            .child(h_seam(p))
            .child(setting_row(
                "Copy automatically",
                "Place captured regions straight onto clipboard",
                copy_toggle,
                p,
                ty,
            )),
        p,
    )
}

fn appearance_pane(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let section_fg = if s.theme == ThemePreset::MatteClay {
        p.header_text
    } else {
        p.text_secondary
    };

    let themes_row = row()
        .w_full()
        .gap(10.0)
        .child(theme_swatch_card(
            "set-theme-charcoal",
            ThemePreset::Charcoal,
            s.theme == ThemePreset::Charcoal,
            p,
            ty,
        ))
        .child(theme_swatch_card(
            "set-theme-stone",
            ThemePreset::Stone,
            s.theme == ThemePreset::Stone,
            p,
            ty,
        ))
        .child(theme_swatch_card(
            "set-theme-clay",
            ThemePreset::MatteClay,
            s.theme == ThemePreset::MatteClay,
            p,
            ty,
        ));

    let fonts_grid = col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(font_option_card(
                    "set-font-geistsf",
                    FontPreset::GeistSf,
                    "Geist UI · SF Mono meta",
                    s.store.font == FontPreset::GeistSf,
                    p,
                ))
                .child(font_option_card(
                    "set-font-sfmono",
                    FontPreset::SfMono,
                    "All Apple SF Mono",
                    s.store.font == FontPreset::SfMono,
                    p,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(font_option_card(
                    "set-font-geist",
                    FontPreset::Geist,
                    "Clean geometric sans",
                    s.store.font == FontPreset::Geist,
                    p,
                ))
                .child(font_option_card(
                    "set-font-geistmono",
                    FontPreset::GeistMono,
                    "All Vercel Geist Mono",
                    s.store.font == FontPreset::GeistMono,
                    p,
                )),
        );

    col()
        .w_full()
        .gap(16.0)
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(text("Surface finish").font(ty.label).color(section_fg))
                .child(themes_row),
        )
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(text("Typography").font(ty.label).color(section_fg))
                .child(style_card(fonts_grid, p)),
        )
}

fn storage_pane(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let dir_str = data_dir().to_string_lossy().into_owned();
    let (file_count, total_bytes) = storage_stats();
    let done_count = s.store.done_count();

    let retention_picker = seg_group(
        row()
            .child(seg_option(
                "set-ret-7",
                "7d",
                s.store.retention_days == 7,
                p,
                ty,
                |s| crate::ui::set_retention_days(s, 7),
            ))
            .child(seg_option(
                "set-ret-30",
                "30d",
                s.store.retention_days == 30,
                p,
                ty,
                |s| crate::ui::set_retention_days(s, 30),
            ))
            .child(seg_option(
                "set-ret-90",
                "90d",
                s.store.retention_days == 90,
                p,
                ty,
                |s| crate::ui::set_retention_days(s, 90),
            ))
            .child(seg_option(
                "set-ret-never",
                "Never",
                s.store.retention_days == 0,
                p,
                ty,
                |s| crate::ui::set_retention_days(s, 0),
            )),
        p,
    );

    let folder_card = style_card(
        col()
            .w_full()
            .child(
                row()
                    .w_full()
                    .px(15.0)
                    .py(12.0)
                    .gap(12.0)
                    .center_y()
                    .child(
                        col()
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0)
                            .h_fit()
                            .justify_center()
                            .gap(3.0)
                            .child(text("Library folder").font(ty.body_medium).color(p.text))
                            .child(text(dir_str).font(ty.mono).color(p.text_muted).truncate()),
                    )
                    .child(style_primary_btn(
                        row()
                            .key("open-folder-btn")
                            .role("button")
                            .h(27.0)
                            .px(11.0)
                            .center()
                            .press_scale(0.97)
                            .on_press(|s: &mut InboxState| {
                                open_data_dir();
                                s.banner = Some("Opened ~/Documents/Blurb in Finder".into());
                            })
                            .child(text("Open Folder").font(ty.label).color(p.primary_text)),
                        p,
                    )),
            )
            .child(h_seam(p))
            .child(setting_row(
                "Auto-delete after",
                "Remove captures and notes older than this",
                retention_picker,
                p,
                ty,
            )),
        p,
    );

    let cleanup_card = style_card(
        col()
            .w_full()
            .child(
                row()
                    .w_full()
                    .px(15.0)
                    .py(12.0)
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
                            .child(text("Disk usage").font(ty.body_medium).color(p.text))
                            .child(
                                text(format!(
                                    "{} items · {} image files · {}",
                                    s.store.items.len(),
                                    file_count,
                                    format_bytes(total_bytes)
                                ))
                                .font(ty.meta)
                                .color(p.text_muted),
                            ),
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
            ),
        p,
    );

    col().w_full().gap(14.0).child(folder_card).child(cleanup_card)
}

fn shortcuts_pane(p: Palette, ty: TypeScale) -> El {
    style_card(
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
    )
}

fn integrations_pane(p: Palette, ty: TypeScale) -> El {
    style_card(
        col()
            .w_full()
            .child(setting_row(
                "MCP server",
                "Copy JSON snippet for Antigravity, OpenCode, or Claude Code",
                style_primary_btn(
                    row()
                        .key("copy-mcp-config")
                        .role("button")
                        .h(27.0)
                        .px(12.0)
                        .center()
                        .press_scale(0.97)
                        .on_press(|s: &mut InboxState, tx: &mut Tx| {
                            crate::ui::copy_mcp_config(s, tx)
                        })
                        .child(text("Copy JSON").font(ty.label).color(p.primary_text)),
                    p,
                ),
                p,
                ty,
            ))
            .child(h_seam(p))
            .child(
                col()
                    .w_full()
                    .px(15.0)
                    .py(12.0)
                    .gap(4.0)
                    .child(text("CLI command").font(ty.body_medium).color(p.text))
                    .child(
                        text("snapnote mcp  ·  snapnote list  ·  snapnote add \"...\"")
                            .font(ty.mono)
                            .color(p.text_muted),
                    ),
            ),
        p,
    )
}

pub fn settings_view(s: &InboxState, leading_inset: f32) -> El {
    let p = s.theme.palette();
    let ty = TypeScale::for_font(s.store.font);
    let active_tab = s.settings_tab;
    let is_clay = s.theme == ThemePreset::MatteClay;

    // Left sidebar — clean macOS Settings navigation rail
    let sidebar_bg = if is_clay {
        p.header_bg
    } else {
        p.panel_bot
    };
    let sidebar_border = if is_clay {
        Color::WHITE.alpha(0.16)
    } else {
        p.divider
    };

    let mut nav_list = col().w_full().px(10.0).gap(3.0);
    for tab in SettingsTab::ALL {
        let is_on = tab == active_tab;
        let mut item = row()
            .key(format!("settings-nav-{}", tab.label()))
            .role("tab")
            .checked(is_on)
            .w_full()
            .h(30.0)
            .px(10.0)
            .center_y()
            .radius(R_CTRL)
            .continuous_corners()
            .press_scale(0.98)
            .motion(SPRING_SNAPPY)
            .on_press(move |s: &mut InboxState| s.settings_tab = tab);

        if is_on {
            if is_clay {
                item = item
                    .fill(p.panel_top)
                    .gradient(p.panel_top, p.panel_bot)
                    .border_gradient(1.0, p.border_top, p.border_bot)
                    .box_shadow(inset_top_light(p))
                    .box_shadow(button_contact_shadow(p));
            } else {
                item = item
                    .fill(p.surface)
                    .border_gradient(1.0, p.border_top, p.border_bot)
                    .box_shadow(inset_top_light(p));
            }
        } else {
            item = item.hover(if is_clay {
                Color::WHITE.alpha(0.12)
            } else {
                p.surface.alpha(0.65)
            });
        }

        let label_color = if is_on {
            p.text
        } else if is_clay {
            p.header_muted
        } else {
            p.text_secondary
        };

        nav_list = nav_list.child(item.child(text(tab.label()).font(ty.label).color(label_color)));
    }

    let back_btn = row()
        .key("settings-back")
        .role("button")
        .w_full()
        .h(28.0)
        .px(10.0)
        .center_y()
        .radius(R_CTRL)
        .continuous_corners()
        .hover(if is_clay {
            Color::WHITE.alpha(0.12)
        } else {
            p.surface
        })
        .press_scale(0.98)
        .on_press(|s: &mut InboxState| s.show_settings = false)
        .child(
            text("← Back to Blurb")
                .font(ty.label)
                .color(if is_clay { p.header_muted } else { p.text_secondary }),
        );

    let sidebar = col()
        .key("settings-sidebar")
        .w(176.0)
        .h_full()
        .fill(sidebar_bg)
        // Traffic light drag bar space at top
        .child(
            row()
                .w_full()
                .h(46.0)
                .pl(if leading_inset > 0.0 {
                    leading_inset + 12.0
                } else {
                    16.0
                })
                .center_y()
                .window_drag()
                .child(
                    text("Settings")
                        .font(ty.title)
                        .color(if is_clay { p.header_text } else { p.text }),
                ),
        )
        .child(el().w_full().h(1.0).fill(sidebar_border))
        .child(col().w_full().py(10.0).gap(6.0).child(nav_list))
        .child(spacer())
        .child(el().w_full().h(1.0).fill(sidebar_border))
        .child(col().w_full().padding(10.0).child(back_btn));

    // Right content pane
    let pane_body = match active_tab {
        SettingsTab::General => general_pane(s, p, ty),
        SettingsTab::Appearance => appearance_pane(s, p, ty),
        SettingsTab::Storage => storage_pane(s, p, ty),
        SettingsTab::Shortcuts => shortcuts_pane(p, ty),
        SettingsTab::Integrations => integrations_pane(p, ty),
    };

    let pane_title_color = if is_clay { p.header_text } else { p.text };
    let pane_sub_color = if is_clay { p.header_muted } else { p.text_muted };

    let mut right_pane = col()
        .key("settings-pane")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .h_full()
        .child(
            row()
                .w_full()
                .h(46.0)
                .px(24.0)
                .center_y()
                .window_drag()
                .child(text(active_tab.label()).font(ty.title).color(pane_title_color))
                .child(spacer())
                .child(text(active_tab.subtitle()).font(ty.meta).color(pane_sub_color)),
        )
        .child(el().w_full().h(1.0).fill(sidebar_border))
        .child(
            col()
                .key("settings-pane-scroll")
                .w_full()
                .px(24.0)
                .py(20.0)
                .child(pane_body)
                .scroll(ScrollSpec { stick_bottom: false })
                .grow(1.0)
                .shrink()
                .min_h(0.0),
        );

    if let Some(msg) = &s.banner {
        right_pane = right_pane.child(h_seam(p)).child(
            row()
                .w_full()
                .px(20.0)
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

    el().key("settings-root")
        .w_full()
        .h_full()
        .fill(p.bg_bot)
        .gradient(p.bg_top, p.bg_bot)
        .child(grain_overlay(p))
        .child(
            row()
                .w_full()
                .h_full()
                .child(sidebar)
                .child(el().w(1.0).h_full().fill(sidebar_border))
                .child(right_pane),
        )
}
