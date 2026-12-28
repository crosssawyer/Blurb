//! Native two-column Sidebar Settings view for Blurb.

use rune::{Color, El, Key, KeyEvent, ScrollSpec, Tx, col, el, row, spacer, text, text_input};

use crate::model::{
    BindSlot, CaptureUiStyle, FontPreset, HudDensity, HudFinish, HudPosition, PinDock, PinStyle,
    SoundProfile,
};
use crate::storage::{data_dir, format_bytes, open_data_dir};
use crate::ui::actions::{
    InboxState, clear_completed_items, copy_mcp_config, preview_hud, reset_keybinds,
    set_auto_hide_secs, set_capture_ui_style, set_font, set_hud_density, set_hud_finish,
    set_hud_position, set_pin_dock, set_pin_style, set_retention_days, set_sound_level,
    set_sound_profile_pref, set_theme, toggle_auto_copy, toggle_experimental_pin, toggle_haptics,
    toggle_recording_bind, toggle_show_in_dock,
};
use crate::ui::icons::{
    icon_appearance, icon_arrow_left, icon_close, icon_flask, icon_folder, icon_keyboard,
    icon_play, icon_reset, icon_search, icon_sliders, icon_terminal,
};
use crate::ui::materials::{finish_bottom_rim, material_layer};
use crate::ui::theme::{
    APP_VERSION, Palette, R_CARD, R_CTRL, SPRING_SNAPPY, ThemePreset, TypeScale, banner_bar,
    button_contact_shadow, grain_overlay, h_seam, inset_recess, inset_top_light, seg_button,
    seg_group, style_card, style_primary_btn, style_tactile_btn,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    General,
    Appearance,
    Storage,
    Shortcuts,
    Integrations,
    Experimental,
}

impl SettingsTab {
    pub const ALL: [Self; 6] = [
        Self::General,
        Self::Appearance,
        Self::Storage,
        Self::Shortcuts,
        Self::Integrations,
        Self::Experimental,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Storage => "Storage",
            Self::Shortcuts => "Shortcuts",
            Self::Integrations => "Integrations",
            Self::Experimental => "Experimental",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::General => "Capture bar behavior and clipboard defaults",
            Self::Appearance => "Surface finish and typography",
            Self::Storage => "Local folder location and automatic cleanup",
            Self::Shortcuts => "Global and post-capture keyboard shortcuts",
            Self::Integrations => "Connect local AI agents via MCP",
            Self::Experimental => "Early features you can opt into",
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
    seg_button(key, label, active, 10.0, p, ty, on_press)
}

fn seg_option_tx(
    key: &'static str,
    label: &'static str,
    active: bool,
    p: Palette,
    ty: TypeScale,
    on_press: impl Fn(&mut InboxState, &mut Tx) + 'static,
) -> El {
    let mut b = row()
        .key(key)
        .role("button")
        .label(label)
        .h(25.0)
        .px(8.0)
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
        .child(
            row()
                .h(26.0)
                .min_w(72.0)
                .px(10.0)
                .center()
                .radius(5.5)
                .continuous_corners()
                .fill(p.well.alpha(0.65))
                .border(1.0, p.border)
                .child(text(keys).font(ty.mono).color(p.text_muted)),
        )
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
        .on_press(move |s: &mut InboxState| set_theme(s, preset));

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
        .on_press(move |s: &mut InboxState| set_font(s, preset));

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

pub(crate) fn position_preview_card(
    key: &'static str,
    pos: HudPosition,
    active: bool,
    p: Palette,
    ty: TypeScale,
) -> El {
    let mini_pill = |bg: Color, border: Color, key_color: Color| {
        row()
            .w(54.0)
            .h(14.0)
            .px(4.0)
            .gap(4.0)
            .center_y()
            .radius(4.0)
            .continuous_corners()
            .fill(bg)
            .border(1.0, border)
            .child(el().w(12.0).h(8.0).radius(2.0).fill(p.well))
            .child(spacer())
            .child(el().w(10.0).h(6.0).radius(2.0).fill(key_color))
            .child(el().w(8.0).h(6.0).radius(2.0).fill(p.border_strong))
    };

    let mini_screen = match pos {
        HudPosition::Bottom => col()
            .w_full()
            .h(56.0)
            .radius(5.0)
            .continuous_corners()
            .clip_rounded(5.0)
            .fill(p.bg_bot)
            .gradient(p.bg_top, p.bg_bot)
            .border(1.0, p.border)
            .child(el().w_full().h(6.0).fill(Color::BLACK.alpha(0.28)))
            .child(spacer())
            .child(
                row()
                    .w_full()
                    .pb(6.0)
                    .center()
                    .child(mini_pill(p.panel_top, p.border_strong, p.primary_top)),
            ),
        HudPosition::Top => col()
            .w_full()
            .h(56.0)
            .radius(5.0)
            .continuous_corners()
            .clip_rounded(5.0)
            .fill(p.bg_bot)
            .gradient(p.bg_top, p.bg_bot)
            .border(1.0, p.border)
            .child(el().w_full().h(6.0).fill(Color::BLACK.alpha(0.28)))
            .child(
                row()
                    .w_full()
                    .pt(6.0)
                    .center()
                    .child(mini_pill(p.panel_top, p.border_strong, p.primary_top)),
            )
            .child(spacer()),
        HudPosition::Notch => col()
            .w_full()
            .h(56.0)
            .radius(5.0)
            .continuous_corners()
            .clip_rounded(5.0)
            .fill(p.bg_bot)
            .gradient(p.bg_top, p.bg_bot)
            .border(1.0, p.border)
            .child(
                el().w_full()
                    .h(24.0)
                    .child(
                        el().pin(Some(0.0), Some(0.0), Some(0.0), None)
                            .h(6.0)
                            .fill(Color::BLACK.alpha(0.28)),
                    )
                    .child(
                        col().w_full().items_center().child(
                            col()
                                .w(60.0)
                                .h(22.0)
                                .corners([0.0, 0.0, 6.0, 6.0])
                                .continuous_corners()
                                .fill(Color::BLACK)
                                .border_sides([0.0, 1.0, 1.0, 1.0], Color::WHITE.alpha(0.10))
                                .child(
                                    row()
                                        .w_full()
                                        .h(7.0)
                                        .center()
                                        .child(
                                            el().size(2.5, 2.5)
                                                .radius(1.25)
                                                .fill(Color::WHITE.alpha(0.20)),
                                        ),
                                )
                                .child(
                                    row()
                                        .w_full()
                                        .grow(1.0)
                                        .px(5.0)
                                        .pb(3.0)
                                        .gap(3.0)
                                        .center_y()
                                        .child(el().w(12.0).h(8.0).radius(2.0).fill(Color::WHITE.alpha(0.14)))
                                        .child(spacer())
                                        .child(el().w(11.0).h(6.0).radius(2.0).fill(p.primary_top))
                                        .child(el().w(9.0).h(6.0).radius(2.0).fill(Color::WHITE.alpha(0.20))),
                                ),
                        ),
                    ),
            )
            .child(spacer()),
    };

    let mut card = col()
        .key(key)
        .role("button")
        .label(pos.label())
        .grow(1.0)
        .padding(8.0)
        .gap(7.0)
        .items_center()
        .radius(R_CARD)
        .continuous_corners()
        .fill(p.panel_bot)
        .gradient(p.panel_top, p.panel_bot)
        .press_scale(0.98)
        .motion(SPRING_SNAPPY)
        .on_press(move |s: &mut InboxState| set_hud_position(s, pos));

    if active {
        card = card
            .border(1.5, p.accent)
            .box_shadow(inset_top_light(p))
            .box_shadow(button_contact_shadow(p));
    } else {
        card = card
            .border_gradient(1.0, p.border_top, p.border_bot)
            .hover_brightness(1.03);
    }

    card.child(mini_screen).child(
        text(pos.label())
            .font(ty.label)
            .color(if active { p.text } else { p.text_secondary }),
    )
}

fn section_heading_color(s: &InboxState, p: Palette) -> Color {
    if s.theme == ThemePreset::MatteClay {
        p.header_text
    } else {
        p.text_secondary
    }
}

fn hud_position_block(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let section_fg = section_heading_color(s, p);
    let is_stack_ui = s.store.capture_ui_style == CaptureUiStyle::FloatingStack;

    let positions_row = row()
        .w_full()
        .gap(10.0)
        .child(position_preview_card(
            "set-hud-bottom",
            HudPosition::Bottom,
            s.hud_position == HudPosition::Bottom,
            p,
            ty,
        ))
        .child(position_preview_card(
            "set-hud-top",
            HudPosition::Top,
            s.hud_position == HudPosition::Top,
            p,
            ty,
        ))
        .child(position_preview_card(
            "set-hud-notch",
            HudPosition::Notch,
            s.hud_position == HudPosition::Notch,
            p,
            ty,
        ));

    let preview_btn = style_tactile_btn(
        row()
            .key("preview-hud-btn")
            .role("button")
            .label("Preview")
            .h(26.0)
            .px(10.0)
            .gap(6.0)
            .center()
            .press_scale(0.97)
            .on_press(|s: &mut InboxState| preview_hud(s))
            .child(icon_play(10.0, p.accent))
            .child(text("Preview").font(ty.small).color(p.text)),
        p,
    );

    let mut stack_dock_row = row().w_full().gap(6.0);
    for dock in PinDock::ALL {
        let active = s.store.pin_dock == dock;
        let btn = row()
            .key(format!("set-pin-dock-{dock:?}"))
            .role("radio")
            .checked(active)
            .grow(1.0)
            .h(30.0)
            .center()
            .radius(R_CTRL)
            .continuous_corners()
            .press_scale(0.97)
            .on_press(move |s: &mut InboxState, tx: &mut Tx| set_pin_dock(s, dock, tx))
            .child(
                text(dock.short_label())
                    .font(ty.small)
                    .color(if active { p.primary_text } else { p.text_secondary }),
            );
        stack_dock_row = stack_dock_row.child(if active {
            style_primary_btn(btn, p)
        } else {
            style_tactile_btn(btn, p)
        });
    }

    col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text(if is_stack_ui {
                        "Floating Stack position"
                    } else {
                        "HUD position"
                    })
                    .font(ty.label)
                    .color(section_fg),
                )
                .child(preview_btn),
        )
        .child(if is_stack_ui {
            stack_dock_row
        } else {
            positions_row
        })
}

fn capture_ui_row(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let ui_style_picker = seg_group(
        row()
            .child(seg_option_tx(
                "set-ui-hud",
                "Classic HUD",
                s.store.capture_ui_style == CaptureUiStyle::Hud,
                p,
                ty,
                |s, tx| set_capture_ui_style(s, CaptureUiStyle::Hud, tx),
            ))
            .child(seg_option_tx(
                "set-ui-stack",
                "Floating Stack",
                s.store.capture_ui_style == CaptureUiStyle::FloatingStack,
                p,
                ty,
                |s, tx| set_capture_ui_style(s, CaptureUiStyle::FloatingStack, tx),
            )),
        p,
    );
    setting_row(
        "Capture UI",
        "Classic Notch/Pill HUD or neat Floating Stack in any corner",
        ui_style_picker,
        p,
        ty,
    )
}

fn pin_style_row(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let style_picker = seg_group(
        row()
            .child(seg_option_tx(
                "set-pin-style-clean",
                "Clean",
                s.store.pin_style == PinStyle::Clean,
                p,
                ty,
                |s, tx| set_pin_style(s, PinStyle::Clean, tx),
            ))
            .child(seg_option_tx(
                "set-pin-style-framed",
                "Framed",
                s.store.pin_style == PinStyle::Framed,
                p,
                ty,
                |s, tx| set_pin_style(s, PinStyle::Framed, tx),
            )),
        p,
    );
    setting_row(
        "Floating Stack style",
        "Clean edge-to-edge preview with hover controls, or framed header",
        style_picker,
        p,
        ty,
    )
}

fn hud_density_row(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let density_picker = seg_group(
        row()
            .child(seg_option(
                "set-hud-standard",
                "Standard",
                s.store.hud_density == HudDensity::Standard,
                p,
                ty,
                |s| set_hud_density(s, HudDensity::Standard),
            ))
            .child(seg_option(
                "set-hud-compact",
                "Compact",
                s.store.hud_density == HudDensity::Compact,
                p,
                ty,
                |s| set_hud_density(s, HudDensity::Compact),
            )),
        p,
    );
    setting_row(
        "HUD density",
        "Full card or condensed single-line pill",
        density_picker,
        p,
        ty,
    )
}

fn auto_hide_row(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let delay_picker = seg_group(
        row()
            .child(seg_option(
                "set-delay-5",
                "5s",
                s.store.auto_hide_secs == 5,
                p,
                ty,
                |s| set_auto_hide_secs(s, 5),
            ))
            .child(seg_option(
                "set-delay-10",
                "10s",
                s.store.auto_hide_secs == 10,
                p,
                ty,
                |s| set_auto_hide_secs(s, 10),
            ))
            .child(seg_option(
                "set-delay-stay",
                "Stay",
                s.store.auto_hide_secs == 0,
                p,
                ty,
                |s| set_auto_hide_secs(s, 0),
            )),
        p,
    );
    setting_row(
        "Auto-hide delay",
        "Pauses while hovering; pin to hold indefinitely",
        delay_picker,
        p,
        ty,
    )
}

fn auto_copy_row(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let auto_copy_on = s.store.auto_copy;
    let copy_toggle_base = row()
        .key("set-auto-copy")
        .role("switch")
        .checked(auto_copy_on)
        .h(27.0)
        .px(12.0)
        .center()
        .press_scale(0.97)
        .on_press(|s: &mut InboxState, tx: &mut Tx| toggle_auto_copy(s, tx))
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
    setting_row(
        "Copy automatically",
        "Place captured regions straight onto clipboard",
        copy_toggle,
        p,
        ty,
    )
}

fn show_in_dock_row(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let dock_on = s.store.show_in_dock;
    let dock_toggle_base = row()
        .key("set-show-dock")
        .role("switch")
        .checked(dock_on)
        .h(27.0)
        .px(12.0)
        .center()
        .press_scale(0.97)
        .on_press(|s: &mut InboxState, tx: &mut Tx| toggle_show_in_dock(s, tx))
        .child(
            text(if dock_on { "On" } else { "Off" })
                .font(ty.label)
                .color(if dock_on { p.primary_text } else { p.text_secondary }),
        );
    let dock_toggle = if dock_on {
        style_primary_btn(dock_toggle_base, p)
    } else {
        style_tactile_btn(dock_toggle_base, p)
    };
    setting_row(
        "Show in Dock & ⌘Tab",
        "Open your to-do inbox from the Dock, ⌘Tab, or Spotlight",
        dock_toggle,
        p,
        ty,
    )
}

fn sound_pack_row(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let mut profile_row = row();
    for profile in SoundProfile::ALL {
        profile_row = profile_row.child(seg_option_tx(
            match profile {
                SoundProfile::Classic => "set-sound-classic",
                SoundProfile::Thock => "set-sound-thock",
                SoundProfile::Creamy => "set-sound-creamy",
                SoundProfile::Glass => "set-sound-glass",
            },
            profile.label(),
            s.store.sound_profile == profile,
            p,
            ty,
            move |s, tx| set_sound_profile_pref(s, profile, tx),
        ));
    }
    let sound_profile_picker = seg_group(profile_row, p);
    setting_row(
        "Sound pack",
        "Classic shutter, PBT Thock, Creamy marble, or Glass tones",
        sound_profile_picker,
        p,
        ty,
    )
}

fn sound_volume_row(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let active_vol = if s.store.sound_enabled {
        s.store.sound_volume
    } else {
        0
    };
    let sound_picker = seg_group(
        row()
            .child(seg_option_tx(
                "set-sound-0",
                "Off",
                active_vol == 0,
                p,
                ty,
                |s, tx| set_sound_level(s, 0, tx),
            ))
            .child(seg_option_tx(
                "set-sound-25",
                "25%",
                active_vol > 0 && active_vol <= 35,
                p,
                ty,
                |s, tx| set_sound_level(s, 25, tx),
            ))
            .child(seg_option_tx(
                "set-sound-50",
                "50%",
                active_vol > 35 && active_vol <= 62,
                p,
                ty,
                |s, tx| set_sound_level(s, 50, tx),
            ))
            .child(seg_option_tx(
                "set-sound-75",
                "75%",
                active_vol > 62 && active_vol <= 87,
                p,
                ty,
                |s, tx| set_sound_level(s, 75, tx),
            ))
            .child(seg_option_tx(
                "set-sound-100",
                "100%",
                active_vol > 87,
                p,
                ty,
                |s, tx| set_sound_level(s, 100, tx),
            )),
        p,
    );
    setting_row(
        "Sound volume",
        "Click any level to preview acoustics",
        sound_picker,
        p,
        ty,
    )
}

fn haptics_row(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let haptics_on = s.store.haptics_enabled;
    let haptics_toggle_base = row()
        .key("set-haptics")
        .role("switch")
        .checked(haptics_on)
        .h(27.0)
        .px(12.0)
        .center()
        .press_scale(0.97)
        .on_press(|s: &mut InboxState, tx: &mut Tx| toggle_haptics(s, tx))
        .child(
            text(if haptics_on { "On" } else { "Off" })
                .font(ty.label)
                .color(if haptics_on { p.primary_text } else { p.text_secondary }),
        );
    let haptics_toggle = if haptics_on {
        style_primary_btn(haptics_toggle_base, p)
    } else {
        style_tactile_btn(haptics_toggle_base, p)
    };
    setting_row(
        "Trackpad haptics",
        "Force Touch detents on capture, stack snap, and pin",
        haptics_toggle,
        p,
        ty,
    )
}

fn setup_guide_row(p: Palette, ty: TypeScale) -> El {
    let replay_wizard_btn = style_tactile_btn(
        row()
            .key("set-replay-wizard")
            .role("button")
            .h(28.0)
            .px(11.0)
            .center()
            .press_scale(0.97)
            .on_press(|s: &mut InboxState| {
                s.close_settings();
                s.open_onboarding();
            })
            .child(text("Replay").font(ty.small).color(p.text)),
        p,
    );
    setting_row(
        "Setup guide",
        "Walk through placement, shortcuts, and drag demo",
        replay_wizard_btn,
        p,
        ty,
    )
}

fn updates_row(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let update_control = if let Some(upd) = &s.available_update {
        let url = upd.url.clone();
        style_primary_btn(
            row()
                .key("set-open-update")
                .role("button")
                .h(28.0)
                .px(11.0)
                .center()
                .press_scale(0.97)
                .on_press(move |_: &mut InboxState, tx: &mut Tx| {
                    let _ = tx.open_url(&url);
                })
                .child(
                    text(format!("Get v{} ↗", upd.version))
                        .font(ty.small)
                        .color(p.primary_text),
                ),
            p,
        )
    } else {
        let label = if s.checking_update {
            "Checking…"
        } else {
            "Check"
        };
        style_tactile_btn(
            row()
                .key("set-check-update")
                .role("button")
                .h(28.0)
                .px(11.0)
                .center()
                .press_scale(0.97)
                .on_press(|s: &mut InboxState| s.check_updates_async(true))
                .child(text(label).font(ty.small).color(p.text)),
            p,
        )
    };
    setting_row(
        "Updates",
        if s.available_update.is_some() {
            "New GitHub release ready to install"
        } else {
            "Checks GitHub Releases quietly in the background"
        },
        update_control,
        p,
        ty,
    )
}

fn general_pane(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let section_fg = section_heading_color(s, p);
    let is_stack_ui = s.store.capture_ui_style == CaptureUiStyle::FloatingStack;

    let capture_ui_card = style_card(col().w_full().child(capture_ui_row(s, p, ty)), p);

    let mut behavior_col = col().w_full();
    if is_stack_ui {
        behavior_col = behavior_col
            .child(pin_style_row(s, p, ty))
            .child(h_seam(p));
    } else {
        behavior_col = behavior_col
            .child(hud_density_row(s, p, ty))
            .child(h_seam(p));
    }
    let behavior_card = style_card(
        behavior_col
            .child(auto_hide_row(s, p, ty))
            .child(h_seam(p))
            .child(auto_copy_row(s, p, ty))
            .child(h_seam(p))
            .child(show_in_dock_row(s, p, ty)),
        p,
    );

    let audio_card = style_card(
        col()
            .w_full()
            .child(sound_pack_row(s, p, ty))
            .child(h_seam(p))
            .child(sound_volume_row(s, p, ty))
            .child(h_seam(p))
            .child(haptics_row(s, p, ty)),
        p,
    );

    let app_card = style_card(
        col()
            .w_full()
            .child(setup_guide_row(p, ty))
            .child(h_seam(p))
            .child(updates_row(s, p, ty)),
        p,
    );

    col()
        .w_full()
        .gap(16.0)
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(hud_position_block(s, p, ty))
                .child(capture_ui_card),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(text("Sound & haptics").font(ty.label).color(section_fg))
                .child(audio_card),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(text("Behavior").font(ty.label).color(section_fg))
                .child(behavior_card),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(text("App").font(ty.label).color(section_fg))
                .child(app_card),
        )
}

fn finish_swatch_card(
    key: &'static str,
    swatch_key: &'static str,
    finish: HudFinish,
    detail: &'static str,
    active: bool,
    p: Palette,
    ty: TypeScale,
) -> El {
    let mut mini_pill = el()
        .w_full()
        .h(26.0)
        .radius(13.0)
        .continuous_corners()
        .clip_rounded(13.0)
        .fill(Color::srgb_u8(16, 17, 22))
        .border_gradient(
            1.0,
            Color::WHITE.alpha(0.18),
            finish_bottom_rim(finish),
        );
    if let Some(mat) = material_layer(swatch_key, finish, None, None, 1.0, 1.05, false, [13.0; 4]) {
        mini_pill = mini_pill.child(mat);
    }
    mini_pill = mini_pill.child(
        row()
            .w_full()
            .h_full()
            .center()
            .child(
                el().w(42.0)
                    .h(3.5)
                    .radius(1.75)
                    .fill(Color::WHITE.alpha(0.84)),
            ),
    );

    let preview = col()
        .w_full()
        .h(46.0)
        .px(8.0)
        .center()
        .radius(5.5)
        .continuous_corners()
        .clip_rounded(5.5)
        .fill(Color::srgb_u8(11, 13, 18))
        .border(1.0, p.border_strong)
        .child(mini_pill);

    let mut card = col()
        .key(key)
        .role("button")
        .label(finish.label())
        .grow(1.0)
        .padding(8.0)
        .gap(5.0)
        .items_center()
        .radius(R_CARD)
        .continuous_corners()
        .press_scale(0.98)
        .motion(SPRING_SNAPPY)
        .on_press(move |s: &mut InboxState, tx: &mut Tx| set_hud_finish(s, finish, tx));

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

    card.child(preview)
        .child(
            text(finish.short_label())
                .font(ty.label)
                .color(if active { p.text } else { p.text_secondary }),
        )
        .child(text(detail).font(ty.small).color(p.text_muted))
}

fn surface_finish_block(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let section_fg = section_heading_color(s, p);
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
    col()
        .w_full()
        .gap(8.0)
        .child(text("Surface finish").font(ty.label).color(section_fg))
        .child(themes_row)
}

fn hud_finish_block(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let section_fg = section_heading_color(s, p);
    let finishes_row = row()
        .w_full()
        .gap(10.0)
        .child(finish_swatch_card(
            "set-finish-clean",
            "swatch-clean",
            HudFinish::Clean,
            "Classic matte",
            s.store.hud_finish == HudFinish::Clean,
            p,
            ty,
        ))
        .child(finish_swatch_card(
            "set-finish-afterburner",
            "swatch-afterburner",
            HudFinish::TitaniumAfterburner,
            "Brushed titanium",
            s.store.hud_finish == HudFinish::TitaniumAfterburner,
            p,
            ty,
        ))
        .child(finish_swatch_card(
            "set-finish-caustic",
            "swatch-caustic",
            HudFinish::MetallicCaustic,
            "PVD liquid metal",
            s.store.hud_finish == HudFinish::MetallicCaustic,
            p,
            ty,
        ));
    col()
        .w_full()
        .gap(8.0)
        .child(text("Capture & Notch finish").font(ty.label).color(section_fg))
        .child(finishes_row)
}

fn typography_block(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let section_fg = section_heading_color(s, p);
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
        .gap(8.0)
        .child(text("Typography").font(ty.label).color(section_fg))
        .child(style_card(fonts_grid, p))
}

fn appearance_pane(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    col()
        .w_full()
        .gap(16.0)
        .child(surface_finish_block(s, p, ty))
        .child(hud_finish_block(s, p, ty))
        .child(typography_block(s, p, ty))
}

fn library_folder_row(p: Palette, ty: TypeScale) -> El {
    let dir_str = data_dir().to_string_lossy().into_owned();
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
        ))
}

fn auto_delete_row(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let retention_picker = seg_group(
        row()
            .child(seg_option(
                "set-ret-7",
                "7d",
                s.store.retention_days == 7,
                p,
                ty,
                |s| set_retention_days(s, 7),
            ))
            .child(seg_option(
                "set-ret-30",
                "30d",
                s.store.retention_days == 30,
                p,
                ty,
                |s| set_retention_days(s, 30),
            ))
            .child(seg_option(
                "set-ret-90",
                "90d",
                s.store.retention_days == 90,
                p,
                ty,
                |s| set_retention_days(s, 90),
            ))
            .child(seg_option(
                "set-ret-never",
                "Never",
                s.store.retention_days == 0,
                p,
                ty,
                |s| set_retention_days(s, 0),
            )),
        p,
    );
    setting_row(
        "Auto-delete after",
        "Remove captures and notes older than this",
        retention_picker,
        p,
        ty,
    )
}

fn disk_usage_row(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let (file_count, total_bytes) = s.storage_stats;
    let done_count = s.store.done_count();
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
                .on_press(|s: &mut InboxState| clear_completed_items(s))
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
        ))
}

fn storage_pane(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let folder_card = style_card(
        col()
            .w_full()
            .child(library_folder_row(p, ty))
            .child(h_seam(p))
            .child(auto_delete_row(s, p, ty)),
        p,
    );
    let cleanup_card = style_card(col().w_full().child(disk_usage_row(s, p, ty)), p);
    col().w_full().gap(14.0).child(folder_card).child(cleanup_card)
}

pub(crate) fn bind_row(s: &InboxState, slot: BindSlot, p: Palette, ty: TypeScale) -> El {
    let recording = s.recording_bind == Some(slot);
    let keys_label = if recording {
        "Press keys…".to_owned()
    } else {
        s.store.keybinds.display(slot)
    };

    let mut badge = row()
        .key(format!("bind-{}", slot.label()))
        .role("button")
        .label(slot.label())
        .h(26.0)
        .min_w(72.0)
        .px(10.0)
        .center()
        .radius(5.5)
        .continuous_corners()
        .press_scale(0.97)
        .motion(SPRING_SNAPPY)
        .on_press(move |st: &mut InboxState| toggle_recording_bind(st, slot));

    if recording {
        badge = badge
            .fill(p.well)
            .border(1.5, p.accent)
            .box_shadow(inset_recess(p))
            .child(text(keys_label).font(ty.small).color(p.accent));
    } else {
        badge = badge
            .fill(p.well)
            .border(1.0, p.border_strong)
            .hover(p.surface_hover)
            .box_shadow(inset_recess(p))
            .child(text(keys_label).font(ty.mono).color(p.text));
    }

    row()
        .w_full()
        .px(15.0)
        .py(10.0)
        .gap(12.0)
        .center_y()
        .justify_between()
        .child(text(slot.label()).font(ty.body_medium).color(p.text_secondary))
        .child(badge)
}

fn shortcuts_pane(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let section_fg = if s.theme == ThemePreset::MatteClay {
        p.header_text
    } else {
        p.text_secondary
    };

    let reset_btn = style_tactile_btn(
        row()
            .key("reset-keybinds")
            .role("button")
            .h(26.0)
            .px(10.0)
            .gap(6.0)
            .center()
            .press_scale(0.97)
            .on_press(|st: &mut InboxState| reset_keybinds(st))
            .child(icon_reset(12.0, p.text_secondary))
            .child(text("Reset").font(ty.small).color(p.text)),
        p,
    );

    let mut global_card = col().w_full();
    for (idx, slot) in BindSlot::GLOBAL.iter().enumerate() {
        if idx > 0 {
            global_card = global_card.child(h_seam(p));
        }
        global_card = global_card.child(bind_row(s, *slot, p, ty));
    }
    global_card = global_card
        .child(h_seam(p))
        .child(shortcut_row("⌘,", "Open Settings", p, ty));

    let mut hud_card = col().w_full();
    let mut hud_idx = 0usize;
    for slot in BindSlot::HUD {
        if slot == BindSlot::HudPin && !s.store.experimental_pin {
            continue;
        }
        if hud_idx > 0 {
            hud_card = hud_card.child(h_seam(p));
        }
        hud_card = hud_card.child(bind_row(s, slot, p, ty));
        hud_idx += 1;
    }

    col()
        .w_full()
        .gap(16.0)
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .child(text("Global shortcuts").font(ty.label).color(section_fg))
                        .child(reset_btn),
                )
                .child(style_card(global_card, p)),
        )
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(text("Post-capture HUD keys").font(ty.label).color(section_fg))
                .child(style_card(hud_card, p)),
        )
}

fn mcp_server_row(p: Palette, ty: TypeScale) -> El {
    setting_row(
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
                .on_press(|s: &mut InboxState, tx: &mut Tx| copy_mcp_config(s, tx))
                .child(text("Copy JSON").font(ty.label).color(p.primary_text)),
            p,
        ),
        p,
        ty,
    )
}

fn cli_command_row(p: Palette, ty: TypeScale) -> El {
    col()
        .w_full()
        .px(15.0)
        .py(12.0)
        .gap(4.0)
        .child(text("CLI command").font(ty.body_medium).color(p.text))
        .child(
            text("blurb mcp  ·  blurb list  ·  blurb add \"...\"")
                .font(ty.mono)
                .color(p.text_muted),
        )
}

fn integrations_pane(p: Palette, ty: TypeScale) -> El {
    style_card(
        col()
            .w_full()
            .child(mcp_server_row(p, ty))
            .child(h_seam(p))
            .child(cli_command_row(p, ty)),
        p,
    )
}

fn pin_captures_row(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let exp_pin_on = s.store.experimental_pin;
    let exp_pin_toggle_base = row()
        .key("set-exp-pin")
        .role("switch")
        .checked(exp_pin_on)
        .h(27.0)
        .px(12.0)
        .center()
        .press_scale(0.97)
        .on_press(|s: &mut InboxState, tx: &mut Tx| toggle_experimental_pin(s, tx))
        .child(
            text(if exp_pin_on { "On" } else { "Off" })
                .font(ty.label)
                .color(if exp_pin_on { p.primary_text } else { p.text_secondary }),
        );
    let exp_pin_toggle = if exp_pin_on {
        style_primary_btn(exp_pin_toggle_base, p)
    } else {
        style_tactile_btn(exp_pin_toggle_base, p)
    };
    setting_row(
        "Pin captures",
        "Hover a floating stack on any screen edge until you drag captures over",
        exp_pin_toggle,
        p,
        ty,
    )
}

fn experimental_pane(s: &InboxState, p: Palette, ty: TypeScale) -> El {
    let note_fg = if s.theme == ThemePreset::MatteClay {
        p.header_muted
    } else {
        p.text_muted
    };

    let card = style_card(col().w_full().child(pin_captures_row(s, p, ty)), p);

    col()
        .w_full()
        .gap(12.0)
        .child(card)
        .child(
            text("Experimental features are off by default and may change between releases. Enabling Pin captures also unlocks its shortcut under Shortcuts.")
                .font(ty.meta)
                .color(note_fg)
                .wrap()
                .w_full()
                .px(4.0),
        )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingId {
    // General
    HudPosition,
    CaptureUi,
    PinStyle,
    SoundPack,
    SoundVolume,
    TrackpadHaptics,
    HudDensity,
    AutoHideDelay,
    AutoCopy,
    ShowInDock,
    SetupGuide,
    Updates,
    // Appearance
    SurfaceFinish,
    HudFinish,
    Typography,
    // Storage
    LibraryFolder,
    AutoDelete,
    DiskUsage,
    // Shortcuts
    Bind(BindSlot),
    OpenSettingsShortcut,
    // Integrations
    McpServer,
    CliCommand,
    // Experimental
    PinCaptures,
}

impl SettingId {
    fn is_block(self) -> bool {
        matches!(
            self,
            Self::HudPosition | Self::SurfaceFinish | Self::HudFinish | Self::Typography
        )
    }
}

#[derive(Clone, Copy, Debug)]
struct SettingEntry {
    id: SettingId,
    tab: SettingsTab,
    title: &'static str,
    description: &'static str,
    keywords: &'static str,
}

const SETTINGS_CATALOG: &[SettingEntry] = &[
    // General
    SettingEntry {
        id: SettingId::HudPosition,
        tab: SettingsTab::General,
        title: "HUD position Floating Stack position",
        description: "Bottom Top Notch corner edge dock placement preview",
        keywords: "bar screen top-left top-right bottom-left bottom-right top-middle",
    },
    SettingEntry {
        id: SettingId::CaptureUi,
        tab: SettingsTab::General,
        title: "Capture UI",
        description: "Classic Notch/Pill HUD or neat Floating Stack in any corner",
        keywords: "style mode overlay stack pill notch",
    },
    SettingEntry {
        id: SettingId::PinStyle,
        tab: SettingsTab::General,
        title: "Floating Stack style",
        description: "Clean edge-to-edge preview with hover controls, or framed header",
        keywords: "clean framed hover chrome minimal borderless preview window",
    },
    SettingEntry {
        id: SettingId::SoundPack,
        tab: SettingsTab::General,
        title: "Sound pack",
        description: "Classic shutter, PBT Thock, Creamy marble, or Glass tones",
        keywords: "audio acoustics sfx profile sound effects mechanical keyboard",
    },
    SettingEntry {
        id: SettingId::SoundVolume,
        tab: SettingsTab::General,
        title: "Sound volume",
        description: "Click any level to preview acoustics",
        keywords: "audio mute quiet loud level 25% 50% 75% 100% off sound effects",
    },
    SettingEntry {
        id: SettingId::TrackpadHaptics,
        tab: SettingsTab::General,
        title: "Trackpad haptics",
        description: "Force Touch detents on capture, stack snap, and pin",
        keywords: "vibration tactile feedback macbook",
    },
    SettingEntry {
        id: SettingId::HudDensity,
        tab: SettingsTab::General,
        title: "HUD density",
        description: "Full card or condensed single-line pill",
        keywords: "standard compact size layout",
    },
    SettingEntry {
        id: SettingId::AutoHideDelay,
        tab: SettingsTab::General,
        title: "Auto-hide delay",
        description: "Pauses while hovering; pin to hold indefinitely",
        keywords: "timeout dismiss duration 5s 10s stay timer",
    },
    SettingEntry {
        id: SettingId::AutoCopy,
        tab: SettingsTab::General,
        title: "Copy automatically",
        description: "Place captured regions straight onto clipboard",
        keywords: "auto-copy clipboard paste screenshot",
    },
    SettingEntry {
        id: SettingId::ShowInDock,
        tab: SettingsTab::General,
        title: "Show in Dock & ⌘Tab",
        description: "Open your to-do inbox from the Dock, ⌘Tab, or Spotlight",
        keywords: "cmd+tab command tab menu bar tray icon accessory app switcher",
    },
    SettingEntry {
        id: SettingId::SetupGuide,
        tab: SettingsTab::General,
        title: "Setup guide",
        description: "Walk through placement, shortcuts, and drag demo",
        keywords: "onboarding wizard replay tutorial welcome",
    },
    SettingEntry {
        id: SettingId::Updates,
        tab: SettingsTab::General,
        title: "Updates",
        description: "Checks GitHub Releases quietly in the background",
        keywords: "version release upgrade download check",
    },
    // Appearance
    SettingEntry {
        id: SettingId::SurfaceFinish,
        tab: SettingsTab::Appearance,
        title: "Surface finish",
        description: "Charcoal Stone Matte Clay theme",
        keywords: "dark light mode color palette appearance look",
    },
    SettingEntry {
        id: SettingId::HudFinish,
        tab: SettingsTab::Appearance,
        title: "Capture & Notch finish",
        description: "Classic matte, Brushed titanium, PVD liquid metal",
        keywords: "clean titanium afterburner metallic caustic shader material",
    },
    SettingEntry {
        id: SettingId::Typography,
        tab: SettingsTab::Appearance,
        title: "Typography",
        description: "Geist UI SF Mono Vercel Geist Mono",
        keywords: "font typeface text monospace sans",
    },
    // Storage
    SettingEntry {
        id: SettingId::LibraryFolder,
        tab: SettingsTab::Storage,
        title: "Library folder",
        description: "Open ~/Documents/Blurb in Finder",
        keywords: "directory path location files data folder",
    },
    SettingEntry {
        id: SettingId::AutoDelete,
        tab: SettingsTab::Storage,
        title: "Auto-delete after",
        description: "Remove captures and notes older than this",
        keywords: "retention cleanup expire prune 7d 30d 90d never",
    },
    SettingEntry {
        id: SettingId::DiskUsage,
        tab: SettingsTab::Storage,
        title: "Disk usage",
        description: "Clear done completed items and image files",
        keywords: "storage space bytes size cleanup purge",
    },
    // Shortcuts
    SettingEntry {
        id: SettingId::Bind(BindSlot::Capture),
        tab: SettingsTab::Shortcuts,
        title: "Capture screen region",
        description: "Global shortcut to snap a screenshot",
        keywords: "hotkey keybind shortcut snap screenshot global reset",
    },
    SettingEntry {
        id: SettingId::Bind(BindSlot::QuickNote),
        tab: SettingsTab::Shortcuts,
        title: "Quick note",
        description: "Global shortcut to jot a quick note",
        keywords: "hotkey keybind shortcut note memo global reset",
    },
    SettingEntry {
        id: SettingId::Bind(BindSlot::ToggleInbox),
        tab: SettingsTab::Shortcuts,
        title: "Toggle inbox window",
        description: "Global shortcut to open or hide Blurb inbox",
        keywords: "hotkey keybind shortcut window drawer todo global reset",
    },
    SettingEntry {
        id: SettingId::OpenSettingsShortcut,
        tab: SettingsTab::Shortcuts,
        title: "Open Settings",
        description: "⌘, keyboard shortcut for preferences",
        keywords: "hotkey keybind shortcut preferences cmd comma",
    },
    SettingEntry {
        id: SettingId::Bind(BindSlot::HudNote),
        tab: SettingsTab::Shortcuts,
        title: "Attach note to latest capture",
        description: "Post-capture HUD key",
        keywords: "hotkey keybind shortcut hud note",
    },
    SettingEntry {
        id: SettingId::Bind(BindSlot::HudTodo),
        tab: SettingsTab::Shortcuts,
        title: "Add latest capture to To-Dos",
        description: "Post-capture HUD key",
        keywords: "hotkey keybind shortcut hud todo task",
    },
    SettingEntry {
        id: SettingId::Bind(BindSlot::HudAnnotate),
        tab: SettingsTab::Shortcuts,
        title: "Annotate or blur latest capture",
        description: "Post-capture HUD key",
        keywords: "hotkey keybind shortcut hud draw arrow box blur highlight",
    },
    SettingEntry {
        id: SettingId::Bind(BindSlot::HudPin),
        tab: SettingsTab::Shortcuts,
        title: "Pin latest capture floating on screen",
        description: "Post-capture HUD key",
        keywords: "hotkey keybind shortcut hud pin float",
    },
    // Integrations
    SettingEntry {
        id: SettingId::McpServer,
        tab: SettingsTab::Integrations,
        title: "MCP server",
        description: "Copy JSON snippet for Antigravity, OpenCode, or Claude Code",
        keywords: "ai agent model context protocol json config integration",
    },
    SettingEntry {
        id: SettingId::CliCommand,
        tab: SettingsTab::Integrations,
        title: "CLI command",
        description: "blurb mcp blurb list blurb add",
        keywords: "terminal shell command line integration",
    },
    // Experimental
    SettingEntry {
        id: SettingId::PinCaptures,
        tab: SettingsTab::Experimental,
        title: "Pin captures",
        description: "Hover a floating stack on any screen edge until you drag captures over",
        keywords: "experimental beta lab float sticky notch pin",
    },
];

fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle.is_ascii() {
        let nb = needle.as_bytes();
        return haystack
            .as_bytes()
            .windows(nb.len())
            .any(|w| w.eq_ignore_ascii_case(nb));
    }
    haystack.to_lowercase().contains(&needle.to_lowercase())
}

pub(crate) fn search_settings(s: &InboxState, raw_query: &str) -> Vec<SettingId> {
    let query = raw_query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let tokens: Vec<&str> = query.split_whitespace().collect();
    let mut matches = Vec::new();

    for entry in SETTINGS_CATALOG {
        if entry.id == SettingId::Bind(BindSlot::HudPin) && !s.store.experimental_pin {
            continue;
        }
        let dynamic_keys = match entry.id {
            SettingId::Bind(slot) => Some(s.store.keybinds.display(slot)),
            _ => None,
        };
        let all_match = tokens.iter().all(|tok| {
            contains_ignore_case(entry.title, tok)
                || contains_ignore_case(entry.description, tok)
                || contains_ignore_case(entry.keywords, tok)
                || contains_ignore_case(entry.tab.label(), tok)
                || dynamic_keys
                    .as_deref()
                    .is_some_and(|k| contains_ignore_case(k, tok))
        });
        if all_match {
            matches.push(entry.id);
        }
    }

    matches
}

fn tab_for_setting(id: SettingId) -> SettingsTab {
    SETTINGS_CATALOG
        .iter()
        .find(|e| e.id == id)
        .map(|e| e.tab)
        .unwrap_or(SettingsTab::General)
}

fn tab_icon_el(tab: SettingsTab, size: f32, color: Color) -> El {
    match tab {
        SettingsTab::General => icon_sliders(size, color),
        SettingsTab::Appearance => icon_appearance(size, color),
        SettingsTab::Storage => icon_folder(size, color),
        SettingsTab::Shortcuts => icon_keyboard(size, color),
        SettingsTab::Integrations => icon_terminal(size, color),
        SettingsTab::Experimental => icon_flask(size, color),
    }
}

fn render_setting_item(s: &InboxState, id: SettingId, p: Palette, ty: TypeScale) -> El {
    match id {
        SettingId::HudPosition => hud_position_block(s, p, ty),
        SettingId::CaptureUi => capture_ui_row(s, p, ty),
        SettingId::PinStyle => pin_style_row(s, p, ty),
        SettingId::SoundPack => sound_pack_row(s, p, ty),
        SettingId::SoundVolume => sound_volume_row(s, p, ty),
        SettingId::TrackpadHaptics => haptics_row(s, p, ty),
        SettingId::HudDensity => hud_density_row(s, p, ty),
        SettingId::AutoHideDelay => auto_hide_row(s, p, ty),
        SettingId::AutoCopy => auto_copy_row(s, p, ty),
        SettingId::ShowInDock => show_in_dock_row(s, p, ty),
        SettingId::SetupGuide => setup_guide_row(p, ty),
        SettingId::Updates => updates_row(s, p, ty),
        SettingId::SurfaceFinish => surface_finish_block(s, p, ty),
        SettingId::HudFinish => hud_finish_block(s, p, ty),
        SettingId::Typography => typography_block(s, p, ty),
        SettingId::LibraryFolder => library_folder_row(p, ty),
        SettingId::AutoDelete => auto_delete_row(s, p, ty),
        SettingId::DiskUsage => disk_usage_row(s, p, ty),
        SettingId::Bind(slot) => bind_row(s, slot, p, ty),
        SettingId::OpenSettingsShortcut => shortcut_row("⌘,", "Open Settings", p, ty),
        SettingId::McpServer => mcp_server_row(p, ty),
        SettingId::CliCommand => cli_command_row(p, ty),
        SettingId::PinCaptures => pin_captures_row(s, p, ty),
    }
}

fn search_results_pane(
    s: &InboxState,
    query: &str,
    matches: &[SettingId],
    p: Palette,
    ty: TypeScale,
) -> El {
    let is_clay = s.theme == ThemePreset::MatteClay;
    let section_fg = section_heading_color(s, p);
    let muted_fg = if is_clay { p.header_muted } else { p.text_muted };

    if matches.is_empty() {
        return col()
            .key("settings-search-empty")
            .w_full()
            .py(64.0)
            .center()
            .gap(8.0)
            .child(icon_search(22.0, muted_fg))
            .child(
                text(format!("No settings match \"{query}\""))
                    .font(ty.body_medium)
                    .color(if is_clay { p.header_text } else { p.text_secondary }),
            )
            .child(
                text("Try searching for theme, sound, shortcut, dock, or MCP.")
                    .font(ty.meta)
                    .color(muted_fg),
            )
            .child(
                el().pt(6.0).child(style_tactile_btn(
                    row()
                        .key("settings-search-clear-empty")
                        .role("button")
                        .h(28.0)
                        .px(12.0)
                        .center()
                        .press_scale(0.97)
                        .on_press(|s: &mut InboxState| {
                            s.settings_search.clear();
                            s.settings_search.focused = true;
                        })
                        .child(text("Clear search").font(ty.label).color(p.text)),
                    p,
                )),
            );
    }

    let mut out = col().key("settings-search-results").w_full().gap(18.0);

    for tab in SettingsTab::ALL {
        let tab_matches: Vec<SettingId> = matches
            .iter()
            .copied()
            .filter(|id| tab_for_setting(*id) == tab)
            .collect();
        if tab_matches.is_empty() {
            continue;
        }

        let jump_btn = row()
            .key(format!("search-jump-{}", tab.label()))
            .role("button")
            .h(22.0)
            .px(8.0)
            .center()
            .radius(5.0)
            .continuous_corners()
            .hover(if is_clay {
                Color::WHITE.alpha(0.14)
            } else {
                p.surface
            })
            .press_scale(0.97)
            .on_press(move |s: &mut InboxState| {
                s.settings_tab = tab;
                s.settings_search.clear();
                s.settings_search.focused = false;
                s.recording_bind = None;
                if tab == SettingsTab::Storage {
                    s.refresh_storage_stats_async();
                }
            })
            .child(
                text(format!("Open {} →", tab.label()))
                    .font(ty.small)
                    .color(muted_fg),
            );

        let mut group = col()
            .key(format!("search-group-{}", tab.label()))
            .w_full()
            .gap(10.0)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .child(
                        row()
                            .gap(7.0)
                            .center_y()
                            .child(tab_icon_el(tab, 13.0, if is_clay { p.header_text } else { p.accent }))
                            .child(text(tab.label()).font(ty.body_medium).color(section_fg)),
                    )
                    .child(jump_btn),
            );

        let mut row_items: Vec<SettingId> = Vec::new();
        for id in tab_matches {
            if id.is_block() {
                if !row_items.is_empty() {
                    let mut card_col = col().w_full();
                    for (idx, rid) in row_items.drain(..).enumerate() {
                        if idx > 0 {
                            card_col = card_col.child(h_seam(p));
                        }
                        card_col = card_col.child(render_setting_item(s, rid, p, ty));
                    }
                    group = group.child(style_card(card_col, p));
                }
                group = group.child(render_setting_item(s, id, p, ty));
            } else {
                row_items.push(id);
            }
        }
        if !row_items.is_empty() {
            let mut card_col = col().w_full();
            for (idx, rid) in row_items.into_iter().enumerate() {
                if idx > 0 {
                    card_col = card_col.child(h_seam(p));
                }
                card_col = card_col.child(render_setting_item(s, rid, p, ty));
            }
            group = group.child(style_card(card_col, p));
        }

        out = out.child(group);
    }

    out
}

pub fn settings_view(s: &InboxState, leading_inset: f32) -> El {
    let p = s.theme.palette();
    let ty = TypeScale::for_font(s.store.font);
    let active_tab = s.settings_tab;
    let is_clay = s.theme == ThemePreset::MatteClay;
    let query_trimmed = s.settings_search.text.trim();
    let is_searching = !query_trimmed.is_empty();
    let matches = if is_searching {
        search_settings(s, query_trimmed)
    } else {
        Vec::new()
    };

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

    let search_focused = s.settings_search.focused;
    let search_bg = if is_clay {
        Color::BLACK.alpha(0.16)
    } else {
        p.well
    };
    let search_border = if search_focused {
        if is_clay {
            p.header_text.alpha(0.75)
        } else {
            p.accent
        }
    } else if is_clay {
        Color::WHITE.alpha(0.20)
    } else {
        p.border
    };
    let search_fg = if is_clay { p.header_text } else { p.text };
    let search_placeholder = if is_clay {
        p.header_muted.alpha(0.75)
    } else {
        p.text_muted
    };
    let search_icon_fg = if search_focused {
        if is_clay { p.header_text } else { p.accent }
    } else if is_clay {
        p.header_muted
    } else {
        p.text_muted
    };

    let search_input = text_input(&s.settings_search, ty.label)
        .key("settings-search-input")
        .label("Search settings")
        .single_line()
        .w_full()
        .shrink()
        .min_w(0.0)
        .color(search_fg)
        .placeholder("Search", search_placeholder)
        .on_edit(|s: &mut InboxState| &mut s.settings_search)
        .on_input_key(|s: &mut InboxState, ev: &KeyEvent, _| {
            if ev.key == Key::Escape {
                if !s.settings_search.text.is_empty() {
                    s.settings_search.clear();
                } else {
                    s.settings_search.focused = false;
                }
                return true;
            }
            false
        })
        .on_submit(|s: &mut InboxState, _| {
            s.settings_search.focused = false;
        });

    let mut search_bar = row()
        .key("settings-search-bar")
        .w_full()
        .h(30.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(R_CTRL)
        .continuous_corners()
        .fill(search_bg)
        .border(1.0, search_border)
        .box_shadow(inset_recess(p))
        .child(icon_search(12.5, search_icon_fg))
        .child(search_input);

    if !s.settings_search.text.is_empty() {
        search_bar = search_bar.child(
            row()
                .key("settings-search-clear")
                .role("button")
                .label("Clear search")
                .size(16.0, 16.0)
                .center()
                .radius(8.0)
                .hover(if is_clay {
                    Color::WHITE.alpha(0.18)
                } else {
                    p.surface_hover
                })
                .press_scale(0.92)
                .on_press(|s: &mut InboxState| {
                    s.settings_search.clear();
                })
                .child(icon_close(9.5, search_placeholder)),
        );
    }

    let mut nav_list = col().w_full().px(10.0).gap(3.0);
    for tab in SettingsTab::ALL {
        let is_on = !is_searching && tab == active_tab;
        let tab_match_count = if is_searching {
            matches.iter().filter(|id| tab_for_setting(**id) == tab).count()
        } else {
            0
        };
        let dimmed = is_searching && tab_match_count == 0;

        let mut item = row()
            .key(format!("settings-nav-{}", tab.label()))
            .role("tab")
            .checked(is_on)
            .w_full()
            .h(32.0)
            .px(10.0)
            .gap(9.0)
            .center_y()
            .radius(R_CTRL)
            .continuous_corners()
            .press_scale(0.98)
            .motion(SPRING_SNAPPY)
            .on_press(move |s: &mut InboxState| {
                s.settings_tab = tab;
                s.settings_search.clear();
                s.settings_search.focused = false;
                s.recording_bind = None;
                if tab == SettingsTab::Storage {
                    s.refresh_storage_stats_async();
                }
            });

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
        } else if dimmed {
            if is_clay {
                p.header_muted.alpha(0.45)
            } else {
                p.text_muted.alpha(0.55)
            }
        } else if is_clay {
            p.header_muted
        } else {
            p.text_secondary
        };

        let icon_color = if is_on || tab_match_count > 0 {
            if is_clay && !is_on {
                p.header_text
            } else {
                p.accent
            }
        } else if dimmed {
            if is_clay {
                p.header_muted.alpha(0.40)
            } else {
                p.text_muted.alpha(0.45)
            }
        } else if is_clay {
            p.header_muted
        } else {
            p.text_muted
        };

        item = item
            .child(tab_icon_el(tab, 14.0, icon_color))
            .child(text(tab.label()).font(ty.label).color(label_color));

        if tab_match_count > 0 {
            let badge_bg = if is_clay {
                Color::WHITE.alpha(0.20)
            } else {
                p.accent.alpha(0.16)
            };
            let badge_fg = if is_clay { p.header_text } else { p.accent };
            item = item.child(spacer()).child(
                row()
                    .h(18.0)
                    .min_w(18.0)
                    .px(5.0)
                    .center()
                    .radius(9.0)
                    .fill(badge_bg)
                    .child(
                        text(tab_match_count.to_string())
                            .font(ty.small)
                            .color(badge_fg),
                    ),
            );
        }

        nav_list = nav_list.child(item);
    }

    let back_color = if is_clay { p.header_muted } else { p.text_secondary };
    let back_btn = row()
        .key("settings-back")
        .role("button")
        .w_full()
        .h(30.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(R_CTRL)
        .continuous_corners()
        .hover(if is_clay {
            Color::WHITE.alpha(0.12)
        } else {
            p.surface
        })
        .press_scale(0.98)
        .on_press(|s: &mut InboxState| {
            s.close_settings();
        })
        .child(icon_arrow_left(13.0, back_color))
        .child(text("Back to Blurb").font(ty.label).color(back_color));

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
        .child(
            col()
                .w_full()
                .py(10.0)
                .gap(8.0)
                .child(el().w_full().px(10.0).child(search_bar))
                .child(nav_list),
        )
        .child(spacer())
        .child(el().w_full().h(1.0).fill(sidebar_border))
        .child(
            col()
                .w_full()
                .px(10.0)
                .pt(8.0)
                .pb(10.0)
                .gap(4.0)
                .child(back_btn)
                .child({
                    let mut ver_col = col()
                        .key("settings-version")
                        .w_full()
                        .px(10.0)
                        .pt(2.0)
                        .gap(5.0)
                        .child(
                            text(format!("Blurb {APP_VERSION}"))
                                .font(ty.meta)
                                .color(if is_clay {
                                    p.header_muted.alpha(0.72)
                                } else {
                                    p.text_muted.alpha(0.75)
                                }),
                        );
                    if let Some(upd) = &s.available_update {
                        let url = upd.url.clone();
                        let badge_bg = if is_clay {
                            Color::WHITE.alpha(0.18)
                        } else {
                            p.primary_top.alpha(0.16)
                        };
                        let badge_border = if is_clay {
                            Color::WHITE.alpha(0.30)
                        } else {
                            p.primary_top.alpha(0.40)
                        };
                        let badge_fg = if is_clay { p.header_text } else { p.primary_top };
                        ver_col = ver_col.child(
                            row()
                                .key("settings-update-pill")
                                .role("button")
                                .h(20.0)
                                .px(7.0)
                                .gap(5.0)
                                .center()
                                .radius(10.0)
                                .continuous_corners()
                                .fill(badge_bg)
                                .border(1.0, badge_border)
                                .hover(badge_border.alpha(0.28))
                                .press_scale(0.96)
                                .motion(SPRING_SNAPPY)
                                .on_press(move |_: &mut InboxState, tx: &mut Tx| {
                                    let _ = tx.open_url(&url);
                                })
                                .child(el().size(5.0, 5.0).radius(2.5).fill(badge_fg))
                                .child(
                                    text(format!("v{} available ↗", upd.version))
                                        .font(ty.small)
                                        .color(badge_fg),
                                ),
                        );
                    }
                    ver_col
                }),
        );

    // Right content pane
    let pane_body = if is_searching {
        search_results_pane(s, query_trimmed, &matches, p, ty)
    } else {
        match active_tab {
            SettingsTab::General => general_pane(s, p, ty),
            SettingsTab::Appearance => appearance_pane(s, p, ty),
            SettingsTab::Storage => storage_pane(s, p, ty),
            SettingsTab::Shortcuts => shortcuts_pane(s, p, ty),
            SettingsTab::Integrations => integrations_pane(p, ty),
            SettingsTab::Experimental => experimental_pane(s, p, ty),
        }
    };

    let pane_title_color = if is_clay { p.header_text } else { p.text };
    let pane_sub_color = if is_clay { p.header_muted } else { p.text_muted };
    let pane_title = if is_searching {
        "Search Results"
    } else {
        active_tab.label()
    };
    let pane_subtitle = if is_searching {
        match matches.len() {
            0 => "No matches".to_owned(),
            1 => "1 match".to_owned(),
            n => format!("{n} matches"),
        }
    } else {
        active_tab.subtitle().to_owned()
    };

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
                .child(text(pane_title).font(ty.title).color(pane_title_color))
                .child(spacer())
                .child(text(pane_subtitle).font(ty.meta).color(pane_sub_color)),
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
        right_pane = right_pane.child(h_seam(p)).child(banner_bar(
            "dismiss-settings-banner",
            20.0,
            msg,
            p,
            ty,
            |s: &mut InboxState| s.banner = None,
        ));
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

#[cfg(test)]
mod tests {
    use std::sync::{Arc, OnceLock};

    use super::*;
    use crate::model::StoreData;

    fn test_state() -> InboxState {
        InboxState::from_store(StoreData::default(), Arc::new(OnceLock::new()))
    }

    #[test]
    fn empty_or_whitespace_query_returns_no_results() {
        let s = test_state();
        assert!(search_settings(&s, "").is_empty());
        assert!(search_settings(&s, "   ").is_empty());
    }

    #[test]
    fn multi_token_search_matches_across_title_description_and_keywords() {
        let s = test_state();
        let sound_pack = search_settings(&s, "sound thock");
        assert_eq!(sound_pack, vec![SettingId::SoundPack]);

        let theme = search_settings(&s, "dark theme");
        assert_eq!(theme, vec![SettingId::SurfaceFinish]);

        let mcp = search_settings(&s, "mcp json");
        assert_eq!(mcp, vec![SettingId::McpServer]);

        let dock = search_settings(&s, "dock");
        assert!(dock.contains(&SettingId::ShowInDock));
    }

    #[test]
    fn search_respects_experimental_pin_visibility_and_live_keybinds() {
        let mut s = test_state();
        assert!(!search_settings(&s, "pin float").contains(&SettingId::Bind(BindSlot::HudPin)));

        s.store.experimental_pin = true;
        assert!(search_settings(&s, "pin float").contains(&SettingId::Bind(BindSlot::HudPin)));

        let cap_display = s.store.keybinds.display(BindSlot::Capture);
        assert!(search_settings(&s, &cap_display).contains(&SettingId::Bind(BindSlot::Capture)));
    }
}
