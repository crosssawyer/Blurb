//! Clean, minimalist To-Do & Captures Inbox for Blurb.

use rune::{
    Color, El, Key, KeyEvent, ScrollSpec, SurfaceFit, TextStyle, Tx, col, el, row, spacer, text,
    text_input,
};

use crate::store::CaptureItem;
use crate::ui::InboxState;
use crate::ui::theme::{
    Palette, R_CARD, R_CTRL, SPRING_SNAPPY, font_body, font_body_medium, font_label, font_meta,
    font_small, font_title, h_seam,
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

fn filter_bar(active: FilterTab, p: Palette) -> El {
    let active_idx = active.index();
    let mut bg_row = row().key("filter-bg").absolute(2.0, 2.0).size(228.0, 24.0);
    for (idx, _) in FilterTab::ALL.iter().enumerate() {
        let mut slot = el().key(format!("filter-slot-{idx}")).grow(1.0).h_full();
        if idx == active_idx {
            slot = slot.child(
                el().key(format!("filter-pill-{idx}"))
                    .matched("filter-pill")
                    .matched_in_place()
                    .w_full()
                    .h_full()
                    .radius(R_CTRL - 1.0)
                    .fill(p.panel)
                    .border(1.0, p.border_strong),
            );
        }
        bg_row = bg_row.child(slot);
    }

    let mut label_row = row().key("filter-labels").absolute(2.0, 2.0).size(228.0, 24.0);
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
                .on_press(move |s: &mut InboxState| s.filter = tab_val)
                .child(
                    text(tab.label())
                        .font(font_label())
                        .color(if is_on { p.text } else { p.text_secondary }),
                ),
        );
    }

    el().key("filter-track")
        .size(232.0, 28.0)
        .radius(R_CTRL)
        .clip_rounded(R_CTRL)
        .fill(p.well)
        .border(1.0, p.border)
        .child(bg_row)
        .child(label_row)
}

fn tag_chip(tag: &str, p: Palette) -> El {
    row()
        .h(18.0)
        .px(6.0)
        .center()
        .radius(4.0)
        .fill(p.surface)
        .child(
            text(format!("#{tag}"))
                .font(font_small())
                .color(p.text_secondary),
        )
}

fn item_row(s: &InboxState, item: &CaptureItem, p: Palette) -> El {
    let id = item.id;
    let is_todo = item.is_todo;
    let done = item.done;
    let has_img = item.has_image();

    let leading = if is_todo {
        el().key("check")
            .role("checkbox")
            .checked(done)
            .size(16.0, 16.0)
            .radius(4.0)
            .center()
            .fill(if done { p.accent } else { Color::TRANSPARENT })
            .border(1.25, if done { p.accent } else { p.border_strong })
            .press_scale(0.90)
            .motion(SPRING_SNAPPY)
            .on_press(move |s: &mut InboxState, _tx: &mut Tx| {
                crate::ui::toggle_item_done(s, id);
            })
            .children(done.then(|| {
                text("✓")
                    .font(TextStyle::new(10.5, 750.0))
                    .color(Color::WHITE)
            }))
    } else {
        el().key("snap-mark")
            .size(16.0, 16.0)
            .center()
            .child(el().size(6.0, 6.0).radius(3.0).fill(p.border_strong))
    };

    let mut meta_parts = vec![item.relative_time()];
    if let Some(app) = &item.source_app
        && !app.is_empty()
    {
        meta_parts.push(app.clone());
    }
    let meta_text = meta_parts.join(" · ");

    let mut meta_row = row().gap(6.0).center_y().child(
        text(meta_text)
            .font(font_meta())
            .color(p.text_muted),
    );
    for tag in item.tags.iter().take(4) {
        meta_row = meta_row.child(tag_chip(tag, p));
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
                .font(font_body_medium())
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
                .font(font_meta())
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
        let thumb_box = el()
            .key(format!("thumb-{id}"))
            .size(66.0, 44.0)
            .radius(4.0)
            .clip_rounded(4.0)
            .fill(p.well)
            .border(1.0, p.border)
            .press_scale(0.97)
            .on_press(move |s: &mut InboxState| {
                crate::ui::begin_annotate_in_inbox(s, id);
            });
        let thumb_el = if let Some(px) = s.thumbs.get(&id) {
            thumb_box.child(el().w_full().h_full().pixels_fit(px, SurfaceFit::Fill))
        } else {
            thumb_box
                .center()
                .child(text("PNG").font(font_small()).color(p.text_muted))
        };
        row_el = row_el.child(thumb_el);
    }

    row_el = row_el.child(body_col);

    let mut actions = row().gap(4.0).center_y();
    if !is_todo {
        actions = actions.child(
            row()
                .key(format!("promote-{id}"))
                .role("button")
                .h(25.0)
                .px(8.0)
                .center()
                .radius(R_CTRL)
                .fill(p.surface)
                .hover(p.surface_hover)
                .border(1.0, p.border)
                .press_scale(0.96)
                .on_press(move |s: &mut InboxState| {
                    crate::ui::promote_item_in_inbox(s, id);
                })
                .child(text("+ To-Do").font(font_small()).color(p.text)),
        );
    }
    if has_img {
        actions = actions
            .child(
                row()
                    .key(format!("copy-{id}"))
                    .role("button")
                    .h(25.0)
                    .px(8.0)
                    .center()
                    .radius(R_CTRL)
                    .hover(p.surface_hover)
                    .press_scale(0.96)
                    .on_press(move |s: &mut InboxState, tx: &mut Tx| {
                        crate::ui::copy_item_image(s, id, tx);
                    })
                    .child(text("Copy").font(font_small()).color(p.text_secondary)),
            )
            .child(
                row()
                    .key(format!("ann-{id}"))
                    .role("button")
                    .h(25.0)
                    .px(8.0)
                    .center()
                    .radius(R_CTRL)
                    .hover(p.surface_hover)
                    .press_scale(0.96)
                    .on_press(move |s: &mut InboxState| {
                        crate::ui::begin_annotate_in_inbox(s, id);
                    })
                    .child(text("Edit").font(font_small()).color(p.text_secondary)),
            );
    }
    actions = actions.child(
        row()
            .key(format!("del-{id}"))
            .role("button")
            .size(25.0, 25.0)
            .center()
            .radius(R_CTRL)
            .hover(p.surface_hover)
            .press_scale(0.92)
            .on_press(move |s: &mut InboxState| {
                crate::ui::delete_item(s, id);
            })
            .child(text("×").font(TextStyle::new(14.0, 500.0)).color(p.text_muted)),
    );

    row_el.child(actions)
}

pub fn drawer_view(s: &InboxState, leading_inset: f32) -> El {
    let p = s.theme.palette();
    let open = s.store.open_count();

    let left_pad = if leading_inset > 0.0 {
        leading_inset + 14.0
    } else {
        18.0
    };

    let mut header = row()
        .key("inbox-header")
        .w_full()
        .h(46.0)
        .pl(left_pad)
        .pr(16.0)
        .center_y()
        .gap(8.0)
        .fill(p.panel)
        .window_drag()
        .child(text("Blurb").font(font_title()).color(p.text));

    if open > 0 {
        header = header.child(
            text(format!("{open} open"))
                .font(font_meta())
                .color(p.text_muted),
        );
    }

    header = header
        .child(spacer())
        .child(
            row()
                .key("open-settings")
                .role("button")
                .h(27.0)
                .px(10.0)
                .center()
                .radius(R_CTRL)
                .hover(p.surface)
                .press_scale(0.97)
                .on_press(|s: &mut InboxState| {
                    s.show_settings = true;
                })
                .child(text("Settings").font(font_label()).color(p.text_secondary)),
        )
        .child(
            row()
                .key("inbox-snap-btn")
                .role("button")
                .h(27.0)
                .px(12.0)
                .center()
                .radius(R_CTRL)
                .fill(p.accent)
                .hover(p.accent.alpha(0.90))
                .press_scale(0.97)
                .on_press(|s: &mut InboxState| {
                    crate::ui::trigger_screen_capture(&s.handles);
                })
                .child(text("Snap").font(font_label()).color(Color::WHITE)),
        );

    let quick_input = text_input(&s.quick_add, font_body())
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
        .on_submit(|s: &mut InboxState, _tx: &mut Tx| {
            crate::ui::submit_inbox_quick_add(s);
        });

    let add_bar = row()
        .key("inbox-add-bar")
        .w_full()
        .h(36.0)
        .px(12.0)
        .center_y()
        .radius(R_CARD)
        .fill(p.panel)
        .border(1.0, p.border_strong)
        .child(quick_input);

    let filtered: Vec<&CaptureItem> = s
        .store
        .items
        .iter()
        .filter(|it| s.filter.matches(it))
        .collect();

    let list_el = if filtered.is_empty() {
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
            .child(text(title).font(font_body_medium()).color(p.text_secondary))
            .child(text(sub).font(font_meta()).color(p.text_muted))
    } else {
        let mut group = col()
            .key("inbox-list")
            .w_full()
            .radius(R_CARD)
            .clip_rounded(R_CARD)
            .fill(p.panel)
            .border(1.0, p.border);
        for (idx, item) in filtered.iter().enumerate() {
            if idx > 0 {
                group = group.child(h_seam(p));
            }
            group = group.child(item_row(s, item, p));
        }
        group
    };

    let mut root = col()
        .key("inbox-root")
        .w_full()
        .h_full()
        .fill(p.bg)
        .child(header)
        .child(h_seam(p))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(16.0)
                .gap(12.0)
                .child(add_bar)
                .child(row().w_full().center_y().child(filter_bar(s.filter, p)))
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
                        .key("dismiss-banner")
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
