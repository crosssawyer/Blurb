//! Centered, tactile minimalist To-Do & Captures Inbox for Blurb.

use std::io::Write;

use rune::{
    Color, Cursor, DragItem, El, GrowthSpec, Key, KeyEvent, ScrollSpec, SurfaceFit, Tx, col, el,
    row, text, text_input,
};

use crate::model::{CaptureItem, unix_now};
use crate::sound::{TactileCue, trigger};
use crate::ui::actions::{
    InboxState, begin_annotate_in_inbox, copy_item_image, delete_item, pin_item_in_inbox,
    promote_item_in_inbox, submit_inbox_quick_add, toggle_item_done, trigger_screen_capture,
};
use crate::ui::icons::{
    icon_camera, icon_check, icon_close, icon_copy, icon_pencil, icon_pin, icon_plus, icon_sliders,
};
use crate::ui::theme::{
    APP_VERSION, Palette, R_CARD, R_CTRL, SPRING_SNAPPY, ThemePreset, TypeScale, banner_bar,
    button_contact_shadow, grain_overlay, h_seam, header_divider, inset_recess, inset_top_light,
    style_card, style_primary_btn, style_tactile_btn,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilterTab {
    #[default]
    Open,
    Snaps,
    Done,
}

impl FilterTab {
    pub const ALL: [Self; 3] = [Self::Open, Self::Snaps, Self::Done];

    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "To-Dos",
            Self::Snaps => "Snaps",
            Self::Done => "Done",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Open => 0,
            Self::Snaps => 1,
            Self::Done => 2,
        }
    }

    pub fn matches(self, item: &CaptureItem) -> bool {
        match self {
            Self::Open => item.is_todo && !item.done,
            Self::Snaps => item.has_image(),
            Self::Done => item.is_todo && item.done,
        }
    }
}

fn filter_bar(active: FilterTab, p: Palette, ty: TypeScale) -> El {
    let active_idx = active.index();
    let mut bg_row = row().key("filter-bg").absolute(3.0, 3.0).size(246.0, 25.0);
    for (idx, _) in FilterTab::ALL.iter().enumerate() {
        let mut slot = el().key(format!("filter-slot-{idx}")).grow(1.0).h_full();
        if idx == active_idx {
            slot = slot.child(
                el().key(format!("filter-pill-{idx}"))
                    .matched("filter-pill")
                    .matched_in_place()
                    .w_full()
                    .h_full()
                    .radius(5.5)
                    .continuous_corners()
                    .fill(p.panel_bot)
                    .gradient(p.panel_top, p.panel_bot)
                    .border_gradient(1.0, p.border_top, p.border_bot)
                    .box_shadow(inset_top_light(p))
                    .box_shadow(button_contact_shadow(p)),
            );
        }
        bg_row = bg_row.child(slot);
    }

    let mut label_row = row().key("filter-labels").absolute(3.0, 3.0).size(246.0, 25.0);
    for (idx, tab) in FilterTab::ALL.iter().enumerate() {
        let is_on = idx == active_idx;
        let tab_val = *tab;
        label_row = label_row.child(
            el().key(format!("filter-btn-{idx}"))
                .grow(1.0)
                .h_full()
                .center()
                .role("tab")
                .label(tab.label())
                .checked(is_on)
                .on_press(move |s: &mut InboxState, tx: &mut Tx| {
                    s.set_filter(tab_val);
                    trigger(tx, TactileCue::Tick);
                })
                .child(
                    text(tab.label())
                        .font(ty.label)
                        .color(if is_on { p.text } else { p.text_secondary }),
                ),
        );
    }

    el().key("filter-track")
        .size(252.0, 31.0)
        .radius(7.5)
        .continuous_corners()
        .clip_rounded(7.5)
        .fill(p.well)
        .box_shadow(inset_recess(p))
        .child(bg_row)
        .child(label_row)
}

fn tag_chip(tag: &str, p: Palette, ty: TypeScale) -> El {
    row()
        .h(18.0)
        .px(6.0)
        .center()
        .radius(4.5)
        .continuous_corners()
        .fill(p.surface)
        .border(1.0, p.border)
        .child(
            text(format!("#{tag}"))
                .font(ty.small)
                .color(p.text_secondary),
        )
}

fn fmt_item_key(id: u64, buf: &mut [u8; 32]) -> &str {
    let mut cursor = std::io::Cursor::new(&mut buf[..]);
    let _ = write!(cursor, "item-{id}");
    let len = cursor.position() as usize;
    std::str::from_utf8(&buf[..len]).unwrap_or("item")
}

fn item_row(s: &InboxState, item: &CaptureItem, p: Palette, ty: TypeScale, now_unix: u64) -> El {
    let id = item.id;
    let is_todo = item.is_todo;
    let done = item.done;
    let has_img = item.has_image();

    let leading = if is_todo {
        el().key("check")
            .role("checkbox")
            .checked(done)
            .size(16.0, 16.0)
            .radius(4.5)
            .continuous_corners()
            .center()
            .fill(if done { p.check_fill } else { Color::TRANSPARENT })
            .border(1.25, if done { p.check_fill } else { p.border_strong })
            .press_scale(0.90)
            .motion(SPRING_SNAPPY)
            .on_press(move |s: &mut InboxState, tx: &mut Tx| {
                toggle_item_done(s, id, tx);
            })
            .children(done.then(|| icon_check(10.0, p.check_ink)))
    } else {
        el().key("snap-mark")
            .size(16.0, 16.0)
            .center()
            .child(icon_camera(13.0, p.text_muted))
    };

    let mut meta_parts = vec![item.relative_time_at(now_unix)];
    if let Some(app) = &item.source_app
        && !app.is_empty()
    {
        meta_parts.push(app.clone());
    }
    let meta_text = meta_parts.join(" · ");

    let mut meta_row = row().gap(6.0).center_y().child(
        text(meta_text)
            .font(ty.meta)
            .color(p.text_muted),
    );
    for tag in item.tags.iter().take(4) {
        meta_row = meta_row.child(tag_chip(tag, p, ty));
    }

    let mut body_col = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .h_fit()
        .justify_center()
        .gap(3.0)
        .child(
            text(item.display_title())
                .font(ty.body_medium)
                .wrap()
                .w_full()
                .color(if done { p.text_muted } else { p.text }),
        )
        .child(meta_row);

    if let Some(agent_note) = &item.agent_notes
        && !agent_note.trim().is_empty()
    {
        body_col = body_col.child(
            text(agent_note.clone())
                .font(ty.meta)
                .color(p.text_secondary)
                .wrap()
                .w_full(),
        );
    }

    let mut row_el = row()
        .key(format!("item-{id}"))
        .w_full()
        .px(14.0)
        .py(11.0)
        .gap(12.0)
        .center_y()
        .hover(p.surface)
        .child(leading);

    if has_img {
        let drag_path = item.image_path.clone();
        let mut thumb_box = el()
            .key(format!("thumb-{id}"))
            .size(64.0, 42.0)
            .radius(5.0)
            .continuous_corners()
            .clip_rounded(5.0)
            .fill(p.well)
            .border(1.0, p.border)
            .cursor(Cursor::Grab)
            .hover_scale(1.04)
            .press_scale(0.97)
            .motion(SPRING_SNAPPY)
            .on_press(move |s: &mut InboxState| {
                begin_annotate_in_inbox(s, id);
            });
        if let Some(path) = drag_path.filter(|p| !p.is_empty()) {
            thumb_box = thumb_box.drag_out(move |_: &InboxState| Some(DragItem::new().file(&path)));
        }
        let thumb_el = if let Some(px) = s.thumbs.get(&id) {
            thumb_box.child(el().w_full().h_full().pixels_fit(px, SurfaceFit::Fill))
        } else {
            thumb_box
                .center()
                .child(text("PNG").font(ty.small).color(p.text_muted))
        };
        row_el = row_el.child(thumb_el);
    }

    row_el = row_el.child(body_col);

    let mut actions = row().gap(5.0).center_y();
    if !is_todo {
        actions = actions.child(
            style_tactile_btn(
                row()
                    .key(format!("promote-{id}"))
                    .role("button")
                    .h(26.0)
                    .px(9.0)
                    .gap(5.0)
                    .center()
                    .press_scale(0.96)
                    .on_press(move |s: &mut InboxState, tx: &mut Tx| {
                        promote_item_in_inbox(s, id, tx);
                    })
                    .child(icon_plus(10.5, p.text))
                    .child(text("To-Do").font(ty.small).color(p.text)),
                p,
            ),
        );
    }
    if has_img {
        actions = actions
            .child(
                row()
                    .key(format!("copy-{id}"))
                    .role("button")
                    .h(26.0)
                    .px(8.0)
                    .gap(5.0)
                    .center()
                    .radius(R_CTRL)
                    .continuous_corners()
                    .hover(p.surface_hover)
                    .press_scale(0.96)
                    .on_press(move |s: &mut InboxState, tx: &mut Tx| {
                        copy_item_image(s, id, tx);
                    })
                    .child(icon_copy(12.0, p.text_secondary))
                    .child(text("Copy").font(ty.small).color(p.text_secondary)),
            )
            .children(s.store.experimental_pin.then(|| {
                row()
                    .key(format!("pin-{id}"))
                    .role("button")
                    .label("Pin below notch")
                    .h(26.0)
                    .px(7.0)
                    .gap(4.0)
                    .center()
                    .radius(R_CTRL)
                    .continuous_corners()
                    .hover(p.surface_hover)
                    .press_scale(0.96)
                    .on_press(move |s: &mut InboxState, _tx: &mut Tx| {
                        pin_item_in_inbox(s, id);
                    })
                    .child(icon_pin(12.0, p.text_secondary))
                    .child(text("Pin").font(ty.small).color(p.text_secondary))
            }))
            .child(
                row()
                    .key(format!("ann-{id}"))
                    .role("button")
                    .h(26.0)
                    .px(8.0)
                    .gap(5.0)
                    .center()
                    .radius(R_CTRL)
                    .continuous_corners()
                    .hover(p.surface_hover)
                    .press_scale(0.96)
                    .on_press(move |s: &mut InboxState| {
                        begin_annotate_in_inbox(s, id);
                    })
                    .child(icon_pencil(12.0, p.text_secondary))
                    .child(text("Edit").font(ty.small).color(p.text_secondary)),
            );
    }
    actions = actions.child(
        row()
            .key(format!("del-{id}"))
            .role("button")
            .size(26.0, 26.0)
            .center()
            .radius(R_CTRL)
            .continuous_corners()
            .hover(p.surface_hover)
            .press_scale(0.92)
            .on_press(move |s: &mut InboxState| {
                delete_item(s, id);
            })
            .child(icon_close(11.0, p.text_muted)),
    );

    row_el.child(actions)
}

pub fn drawer_view(s: &InboxState, leading_inset: f32) -> El {
    let p = s.theme.palette();
    let ty = TypeScale::for_font(s.store.font);
    let open = s.open_count_cached;
    let now_unix = unix_now();

    // True symmetric 3-column header so "Blurb" is optically dead-center in the window.
    let side_w = (leading_inset + 96.0).max(176.0);

    let mut title_center = row()
        .grow(1.0)
        .center()
        .gap(6.0)
        .child(text("Blurb").font(ty.title).color(p.header_text));
    if open > 0 {
        title_center = title_center.child(
            text(format!("· {open} open"))
                .font(ty.meta)
                .color(p.header_muted),
        );
    }

    let settings_btn = row()
        .key("open-settings")
        .role("button")
        .h(28.0)
        .px(10.0)
        .gap(6.0)
        .center()
        .radius(R_CTRL)
        .continuous_corners()
        .hover(if s.theme == ThemePreset::MatteClay {
            Color::WHITE.alpha(0.14)
        } else {
            p.surface
        })
        .press_scale(0.97)
        .on_press(|s: &mut InboxState| {
            s.show_settings = true;
            s.refresh_storage_stats_async();
        })
        .child(icon_sliders(13.0, p.header_muted))
        .child(text("Settings").font(ty.label).color(p.header_muted));

    let snap_btn = style_primary_btn(
        row()
            .key("inbox-snap-btn")
            .role("button")
            .h(28.0)
            .px(12.0)
            .gap(6.0)
            .center()
            .press_scale(0.97)
            .on_press(|s: &mut InboxState| {
                trigger_screen_capture(&s.handles);
            })
            .child(icon_camera(13.0, p.primary_text))
            .child(text("Snap").font(ty.label).color(p.primary_text)),
        p,
    );

    let header = row()
        .key("inbox-header")
        .w_full()
        .h(46.0)
        .px(16.0)
        .center_y()
        .fill(p.header_bg)
        .window_drag()
        .child(el().w(side_w).h(1.0))
        .child(title_center)
        .child(
            row()
                .w(side_w)
                .justify_end()
                .center_y()
                .gap(6.0)
                .child(settings_btn)
                .child(snap_btn),
        );

    let quick_input = text_input(&s.quick_add, ty.body)
        .key("inbox-quick-add")
        .label("Add a to-do")
        .single_line()
        .w_full()
        .shrink()
        .min_w(0.0)
        .color(p.text)
        .placeholder("Add a to-do...", p.text_muted)
        .on_edit(|s: &mut InboxState| &mut s.quick_add)
        .on_input_key(|s: &mut InboxState, ev: &KeyEvent, _| {
            if ev.key == Key::Escape {
                s.quick_add.focused = false;
                return true;
            }
            false
        })
        .on_submit(|s: &mut InboxState, tx: &mut Tx| {
            submit_inbox_quick_add(s, tx);
        });

    let add_bar = row()
        .key("inbox-add-bar")
        .w_full()
        .h(36.0)
        .px(13.0)
        .gap(9.0)
        .center_y()
        .radius(R_CARD - 1.0)
        .continuous_corners()
        .fill(p.panel_bot)
        .gradient(p.panel_top, p.panel_bot)
        .border_gradient(1.0, p.border_top, p.border_bot)
        .box_shadow(inset_recess(p))
        .child(icon_plus(13.0, p.text_muted))
        .child(quick_input);

    let filtered_len = s.filtered_indices.len();

    let empty_fg = if s.theme == ThemePreset::MatteClay {
        p.header_text
    } else {
        p.text_secondary
    };
    let empty_muted = if s.theme == ThemePreset::MatteClay {
        p.header_muted
    } else {
        p.text_muted
    };

    let list_el = if filtered_len == 0 {
        let (title, sub) = match s.filter {
            FilterTab::Open => ("No open to-dos", "Type above or press ⌥⇧N to add one."),
            FilterTab::Snaps => ("No screenshots yet", "Press ⌥⇧S to capture a region."),
            FilterTab::Done => ("No completed items", "Checked to-dos appear here."),
        };
        col()
            .key("inbox-empty")
            .w_full()
            .py(56.0)
            .center()
            .gap(4.0)
            .child(text(title).font(ty.body_medium).color(empty_fg))
            .child(text(sub).font(ty.meta).color(empty_muted))
    } else {
        style_card(
            col()
                .key("inbox-list")
                .w_full()
                .growth(GrowthSpec::default())
                .virtual_rows_key_with(
                    filtered_len,
                    68.0,
                    |s: &InboxState, idx, emit| {
                        if let Some(&item_idx) = s.filtered_indices.get(idx)
                            && let Some(item) = s.store.items.get(item_idx)
                        {
                            let mut buf = [0u8; 32];
                            emit(fmt_item_key(item.id, &mut buf));
                        }
                    },
                    move |s: &InboxState, idx| {
                        let Some(&item_idx) = s.filtered_indices.get(idx) else {
                            return el();
                        };
                        let Some(item) = s.store.items.get(item_idx) else {
                            return el();
                        };
                        let p = s.theme.palette();
                        let ty = TypeScale::for_font(s.store.font);
                        let row_el = item_row(s, item, p, ty, now_unix);
                        if idx > 0 {
                            col().w_full().child(h_seam(p)).child(row_el)
                        } else {
                            row_el
                        }
                    },
                )
                .virtual_rows_version(s.list_version)
                .virtual_overscan(1.0, 0.5)
                .on_visible_rows(|s: &mut InboxState, range| {
                    s.on_inbox_visible_rows(range);
                    false
                }),
            p,
        )
    };

    let mut content = col()
        .key("inbox-root")
        .w_full()
        .h_full()
        .child(header)
        .child(header_divider(s.theme, p))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(22.0)
                .py(16.0)
                .gap(13.0)
                .items_center()
                .child(add_bar)
                .child(filter_bar(s.filter, p, ty))
                .child(
                    col()
                        .w_full()
                        .child(list_el)
                        .scroll(ScrollSpec { stick_bottom: false })
                        .grow(1.0)
                        .shrink()
                        .min_h(0.0),
                ),
        );

    if let Some(msg) = &s.banner {
        content = content
            .child(h_seam(p))
            .child(banner_bar("dismiss-banner", 16.0, msg, p, ty, |s: &mut InboxState| {
                s.banner = None
            }));
    } else {
        let ver_color = if s.theme == ThemePreset::MatteClay {
            p.header_muted.alpha(0.75)
        } else {
            p.text_muted.alpha(0.75)
        };
        let mut footer = row()
            .key("inbox-version-footer")
            .w_full()
            .px(22.0)
            .pb(10.0)
            .pt(2.0)
            .gap(8.0)
            .center_y()
            .child(text(format!("Blurb {APP_VERSION}")).font(ty.meta).color(ver_color));

        if let Some(upd) = &s.available_update {
            let url = upd.url.clone();
            let badge_bg = if s.theme == ThemePreset::MatteClay {
                Color::WHITE.alpha(0.18)
            } else {
                p.primary_top.alpha(0.16)
            };
            let badge_border = if s.theme == ThemePreset::MatteClay {
                Color::WHITE.alpha(0.30)
            } else {
                p.primary_top.alpha(0.40)
            };
            let badge_fg = if s.theme == ThemePreset::MatteClay {
                p.header_text
            } else {
                p.primary_top
            };
            footer = footer.child(
                row()
                    .key("inbox-update-pill")
                    .role("button")
                    .label(format!("Download Blurb v{}", upd.version))
                    .h(20.0)
                    .px(8.0)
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

        content = content.child(footer);
    }

    el().w_full()
        .h_full()
        .fill(p.bg_bot)
        .gradient(p.bg_top, p.bg_bot)
        .child(grain_overlay(p))
        .child(content)
}
