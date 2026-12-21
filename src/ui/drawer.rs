//! Boxy Industrial To-Do & Visual Captures Inbox Drawer.
//!
//! Features crisp machined seams, recessed filter channel with sliding `matched_in_place`
//! metallic indicator, live `RAPTOR` ⇄ `STAINLESS` theme toggle, square precision checkboxes,
//! framed screenshot thumbnails, stencil `#TAG` labels, and agent notes rail.

use rune::{
    Color, El, Key, KeyEvent, ScrollSpec, SurfaceFit, TextStyle, Transition, Tx, col, el, row,
    spacer, text, text_input,
};

use crate::store::CaptureItem;
use crate::ui::InboxState;
use crate::ui::theme::{
    Palette, R_CARD, R_CTRL, SPRING_GENTLE, SPRING_SNAPPY, font_body, font_keycap, font_mono_brand,
    font_mono_label, font_mono_micro, h_seam, keycap, status_led, v_seam,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilterTab {
    #[default]
    Open,
    Snaps,
    Done,
    All,
}

impl FilterTab {
    pub const ALL: [Self; 4] = [Self::Open, Self::Snaps, Self::Done, Self::All];

    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "OPEN",
            Self::Snaps => "SNAPS",
            Self::Done => "DONE",
            Self::All => "ALL",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Open => 0,
            Self::Snaps => 1,
            Self::Done => 2,
            Self::All => 3,
        }
    }

    pub fn matches(self, item: &CaptureItem) -> bool {
        match self {
            Self::Open => item.is_todo && !item.done,
            Self::Snaps => item.has_image(),
            Self::Done => item.is_todo && item.done,
            Self::All => true,
        }
    }
}

fn filter_bar(active: FilterTab, p: Palette) -> El {
    let active_idx = active.index();
    let mut bg_row = row().key("filter-bg").absolute(2.0, 2.0).size(308.0, 24.0);
    for (idx, _) in FilterTab::ALL.iter().enumerate() {
        let mut slot = el().key(format!("filter-slot-{idx}")).grow(1.0).h_full();
        if idx == active_idx {
            slot = slot.child(
                el().key(format!("filter-pill-{idx}"))
                    .matched("filter-pill")
                    .matched_in_place()
                    .w_full()
                    .h_full()
                    .radius(R_CTRL)
                    .fill(p.panel)
                    .border(1.0, p.border_strong),
            );
        }
        bg_row = bg_row.child(slot);
    }

    let mut label_row = row().key("filter-labels").absolute(2.0, 2.0).size(308.0, 24.0);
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
                        .font(font_mono_micro())
                        .color(if is_on { p.text } else { p.text_muted }),
                ),
        );
    }

    el().key("filter-track")
        .size(312.0, 28.0)
        .radius(R_CARD)
        .clip_rounded(R_CARD)
        .fill(p.well)
        .border(1.0, p.border)
        .child(bg_row)
        .child(label_row)
}

fn tag_stencil(tag: &str, p: Palette) -> El {
    let is_priority = matches!(tag, "exec" | "urgent");
    row()
        .h(17.0)
        .px(5.0)
        .center()
        .radius(R_CTRL)
        .fill(if is_priority { p.signal.alpha(0.14) } else { p.well })
        .border(1.0, if is_priority { p.signal.alpha(0.55) } else { p.border })
        .child(
            text(format!("#{}", tag.to_uppercase()))
                .font(TextStyle::new(9.5, 600.0).mono().tracking(0.4))
                .color(if is_priority { p.signal } else { p.text_secondary }),
        )
}

fn item_row(s: &InboxState, item: &CaptureItem, p: Palette) -> El {
    let id = item.id;
    let is_todo = item.is_todo;
    let done = item.done;
    let has_img = item.has_image();

    // Precision square machined checkbox (for To-Dos) or subtle snap-only marker
    let check = if is_todo {
        el().key("check")
            .role("checkbox")
            .checked(done)
            .size(16.0, 16.0)
            .radius(R_CTRL)
            .center()
            .fill(if done { p.sage } else { p.well })
            .border(1.0, if done { p.sage } else { p.border_strong })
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
        el().key("snap-badge")
            .size(16.0, 16.0)
            .radius(R_CTRL)
            .center()
            .fill(p.well)
            .border(1.0, p.border)
            .child(status_led(p.text_muted, 5.0))
    };

    let mut meta_row = row().gap(6.0).center_y();
    meta_row = meta_row
        .child(
            text(format!("#{:02}", item.id))
                .font(font_mono_micro())
                .color(p.text_muted),
        )
        .child(
            text(item.relative_time().to_uppercase())
                .font(font_mono_micro())
                .color(p.text_muted),
        );
    if let Some(app) = &item.source_app
        && !app.is_empty()
    {
        meta_row = meta_row.child(
            text(format!("// {}", app.to_uppercase()))
                .font(font_mono_micro())
                .color(p.text_muted),
        );
    }
    for tag in item.tags.iter().take(4) {
        meta_row = meta_row.child(tag_stencil(tag, p));
    }

    let mut body_col = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .h_fit()
        .justify_center()
        .gap(5.0)
        .child(
            text(item.display_title())
                .font(font_body())
                .wrap()
                .w_full()
                .color(if done { p.text_muted } else { p.text }),
        )
        .child(meta_row);

    if let Some(agent_note) = &item.agent_notes
        && !agent_note.trim().is_empty()
    {
        body_col = body_col.child(
            row()
                .w_full()
                .radius(R_CTRL)
                .clip_rounded(R_CTRL)
                .fill(p.well)
                .border(1.0, p.border)
                .child(el().w(2.5).h_full().fill(p.signal))
                .child(
                    row()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .px(8.0)
                        .py(5.0)
                        .gap(6.0)
                        .center_y()
                        .child(text("AGENT").font(font_mono_micro()).color(p.signal))
                        .child(
                            text(agent_note.clone())
                                .font(TextStyle::new(11.5, 450.0))
                                .color(p.text_secondary)
                                .wrap()
                                .grow(1.0)
                                .shrink()
                                .min_w(0.0),
                        ),
                ),
        );
    }

    let mut card = row()
        .key(format!("item-{id}"))
        .w_full()
        .px(12.0)
        .py(10.0)
        .gap(12.0)
        .center_y()
        .radius(R_CARD)
        .fill(p.panel)
        .border(1.0, p.border)
        .transition(
            Transition::opacity()
                .combined(Transition::scale(0.98))
                .combined(Transition::offset(0.0, -3.0)),
        )
        .child(check);

    if has_img {
        let thumb_box = el()
            .key(format!("thumb-{id}"))
            .size(72.0, 48.0)
            .radius(R_CTRL)
            .clip_rounded(R_CTRL)
            .fill(p.well)
            .border(1.0, p.border_strong)
            .press_scale(0.97)
            .on_press(move |s: &mut InboxState| {
                crate::ui::begin_annotate_in_inbox(s, id);
            });
        let thumb_el = if let Some(px) = s.thumbs.get(&id) {
            thumb_box.child(el().w_full().h_full().pixels_fit(px, SurfaceFit::Fill))
        } else {
            thumb_box
                .center()
                .child(text("PNG").font(font_mono_micro()).color(p.text_muted))
        };
        card = card.child(thumb_el);
    }

    card = card.child(body_col);

    let mut actions = row().gap(5.0).center_y();
    if !is_todo {
        actions = actions.child(
            row()
                .key(format!("promote-{id}"))
                .role("button")
                .h(24.0)
                .px(8.0)
                .center()
                .radius(R_CTRL)
                .fill(p.signal.alpha(0.14))
                .hover(p.signal.alpha(0.24))
                .border(1.0, p.signal.alpha(0.55))
                .press_scale(0.95)
                .on_press(move |s: &mut InboxState| {
                    crate::ui::promote_item_in_inbox(s, id);
                })
                .child(text("+ TO-DO").font(font_mono_micro()).color(p.signal)),
        );
    }
    if has_img {
        actions = actions
            .child(
                row()
                    .key(format!("copy-{id}"))
                    .role("button")
                    .h(24.0)
                    .px(8.0)
                    .center()
                    .radius(R_CTRL)
                    .fill(p.surface)
                    .hover(p.surface_hover)
                    .border(1.0, p.border)
                    .press_scale(0.95)
                    .on_press(move |s: &mut InboxState, tx: &mut Tx| {
                        crate::ui::copy_item_image(s, id, tx);
                    })
                    .child(text("COPY").font(font_mono_micro()).color(p.text_secondary)),
            )
            .child(
                row()
                    .key(format!("ann-{id}"))
                    .role("button")
                    .h(24.0)
                    .px(8.0)
                    .center()
                    .radius(R_CTRL)
                    .fill(p.surface)
                    .hover(p.surface_hover)
                    .border(1.0, p.border_strong)
                    .press_scale(0.95)
                    .on_press(move |s: &mut InboxState| {
                        crate::ui::begin_annotate_in_inbox(s, id);
                    })
                    .child(text("EDIT").font(font_mono_micro()).color(p.text)),
            );
    }
    actions = actions.child(
        row()
            .key(format!("del-{id}"))
            .role("button")
            .size(24.0, 24.0)
            .center()
            .radius(R_CTRL)
            .hover(p.signal.alpha(0.18))
            .press_scale(0.92)
            .on_press(move |s: &mut InboxState| {
                crate::ui::delete_item(s, id);
            })
            .child(text("×").font(TextStyle::new(13.0, 600.0)).color(p.text_muted)),
    );

    card.child(actions)
}

pub fn drawer_view(s: &InboxState, leading_inset: f32) -> El {
    let p = s.theme.palette();
    let open = s.store.open_count();
    let done = s.store.done_count();
    let total = open + done;
    let ratio = if total == 0 {
        0.0
    } else {
        done as f32 / total as f32
    };

    // Top machined header deck — aligned cleanly to macOS traffic lights via `Titlebar::new(46.0)`.
    let left_pad = if leading_inset > 0.0 {
        leading_inset + 14.0
    } else {
        18.0
    };
    let header = row()
        .key("inbox-header")
        .w_full()
        .h(46.0)
        .pl(left_pad)
        .pr(16.0)
        .center_y()
        .gap(10.0)
        .fill(p.panel)
        .window_drag()
        .child(status_led(p.signal, 7.0))
        .child(text("SNAPNOTE").font(font_mono_brand()).color(p.text))
        .child(v_seam(p, 14.0))
        .child(
            text(format!("{open:02} OPEN  //  {done:02} DONE"))
                .font(font_mono_micro())
                .color(p.text_muted),
        )
        .child(spacer())
        // Clean Settings button (opens dedicated Settings panel)
        .child(
            row()
                .key("open-settings")
                .role("button")
                .h(26.0)
                .px(9.0)
                .gap(6.0)
                .center_y()
                .radius(R_CTRL)
                .fill(p.surface)
                .hover(p.surface_hover)
                .border(1.0, p.border_strong)
                .press_scale(0.96)
                .on_press(|s: &mut InboxState| {
                    s.show_settings = true;
                })
                .child(text("SETTINGS").font(font_mono_micro()).color(p.text_secondary))
                .child(keycap("⌘,", p)),
        )
        .child(
            row()
                .key("inbox-snap-btn")
                .role("button")
                .h(26.0)
                .px(10.0)
                .gap(7.0)
                .center_y()
                .radius(R_CTRL)
                .fill(p.signal)
                .hover(p.signal.alpha(0.88))
                .press_scale(0.96)
                .on_press(|s: &mut InboxState| {
                    crate::ui::trigger_screen_capture(&s.handles);
                })
                .child(text("SNAP").font(font_mono_label()).color(Color::WHITE))
                .child(
                    text("⌥⇧S")
                        .font(font_keycap())
                        .color(Color::WHITE.alpha(0.88)),
                ),
        );

    let quick_input = text_input(&s.quick_add, font_body())
        .key("inbox-quick-add")
        .label("Add a quick blurb or to-do")
        .single_line()
        .w_full()
        .shrink()
        .min_w(0.0)
        .color(p.text)
        .placeholder("Type a quick blurb or to-do (#rail #hr #exec)...", p.text_muted)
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
        .h(34.0)
        .px(10.0)
        .gap(10.0)
        .center_y()
        .radius(R_CARD)
        .fill(p.well)
        .border(1.0, p.border_strong)
        .child(quick_input)
        .child(keycap("↩", p));

    // Thin razor-sharp mechanical progress rail
    let progress_bar = el()
        .key("progress-track")
        .w_full()
        .h(2.0)
        .fill(p.divider)
        .child(
            el().key("progress-fill")
                .w(ratio * 720.0)
                .h(2.0)
                .fill(p.signal)
                .motion(SPRING_GENTLE),
        );

    let filtered: Vec<&CaptureItem> = s
        .store
        .items
        .iter()
        .filter(|it| s.filter.matches(it))
        .collect();

    let mut list = col().key("inbox-list").w_full().gap(6.0);
    if filtered.is_empty() {
        list = list.child(
            col()
                .key("inbox-empty")
                .w_full()
                .py(48.0)
                .center()
                .gap(6.0)
                .child(text("QUEUE EMPTY").font(font_mono_brand()).color(p.text_secondary))
                .child(
                    text("PRESS ⌥⇧S TO SNAP SCREEN  //  ⌥⇧N FOR QUICK BLURB")
                        .font(font_mono_micro())
                        .color(p.text_muted),
                ),
        );
    } else {
        for item in filtered {
            list = list.child(item_row(s, item, p));
        }
    }

    let status_line = s
        .banner
        .as_deref()
        .unwrap_or("MCP READY  //  RUN `snapnote mcp` TO CONNECT YOUR AGENT");

    col()
        .key("inbox-root")
        .w_full()
        .h_full()
        .fill(p.bg)
        .child(header)
        .child(progress_bar)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(16.0)
                .gap(10.0)
                .child(add_bar)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .child(filter_bar(s.filter, p))
                        .child(
                            row()
                                .gap(6.0)
                                .center_y()
                                .child(keycap("⌥⇧N", p))
                                .child(text("NOTE").font(font_mono_micro()).color(p.text_muted))
                                .child(v_seam(p, 11.0))
                                .child(keycap("⌥⇧T", p))
                                .child(text("INBOX").font(font_mono_micro()).color(p.text_muted)),
                        ),
                )
                .child(
                    list.scroll(ScrollSpec { stick_bottom: false })
                        .grow(1.0)
                        .shrink()
                        .min_h(0.0),
                ),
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
