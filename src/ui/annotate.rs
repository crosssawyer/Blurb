//! Centered, tactile Annotation & Privacy Blur Studio for Blurb.

use rune::{
    Color, Cursor, El, Key, KeyEvent, LineCap, Phase, Pixels, Shape, SurfaceFit, TextEdit, Tx,
    canvas, col, el, row, text, text_input,
};

use crate::imaging::RgbaBuffer;
use crate::model::{Annotation, ToolKind};
use crate::sound::{TactileCue, trigger};
use crate::ui::actions::{InboxState, save_annotations_and_copy};
use crate::ui::icons::{
    icon_arrow_left, icon_arrow_tool, icon_blur_tool, icon_box_tool, icon_check,
    icon_highlight_tool, icon_trash, icon_undo,
};
use crate::ui::theme::{
    Palette, R_CARD, R_CTRL, SPRING_SNAPPY, ThemePreset, TypeScale, button_contact_shadow,
    grain_overlay, h_seam, header_divider, inset_recess, inset_top_light, seg_group,
    style_primary_btn,
};

pub struct AnnotateSession {
    pub item_id: u64,
    pub tool: ToolKind,
    pub annotations: Vec<Annotation>,
    pub active_drag: Option<Annotation>,
    /// Stage-sized clean RGBA source so live blur mosaic recomputes in <1ms while dragging.
    pub base_preview: RgbaBuffer,
    pub preview_pixels: Pixels,
    pub note: TextEdit,
    pub add_to_todo: bool,
    pub stage_size: (f32, f32),
}

impl AnnotateSession {
    /// Recomputes live block-pixelated privacy blurs into `preview_pixels`.
    pub fn refresh_blur_preview(&mut self) {
        let blurred = self
            .base_preview
            .with_live_blurs(&self.annotations, self.active_drag.as_ref());
        self.preview_pixels
            .set(blurred.width, blurred.height, blurred.data);
    }

    pub fn undo_last(&mut self) -> bool {
        if let Some(popped) = self.annotations.pop() {
            if popped.kind == ToolKind::Blur {
                self.refresh_blur_preview();
            }
            true
        } else {
            false
        }
    }

    pub fn clear_all(&mut self) -> bool {
        if self.annotations.is_empty() {
            return false;
        }
        let had_blur = self.annotations.iter().any(|a| a.kind == ToolKind::Blur);
        self.annotations.clear();
        if had_blur {
            self.refresh_blur_preview();
        }
        true
    }
}

fn draw_annotations_shape(
    anns: &[Annotation],
    active: Option<&Annotation>,
    w: f32,
    h: f32,
    p: Palette,
) -> Shape {
    let mut shape = Shape::new();
    let total_committed = anns.len();
    for (idx, ann) in anns.iter().chain(active.into_iter()).enumerate() {
        let is_active = idx >= total_committed;
        let ax = ann.x0 * w;
        let ay = ann.y0 * h;
        let bx = ann.x1 * w;
        let by = ann.y1 * h;
        let x0 = ax.min(bx);
        let y0 = ay.min(by);
        let rw = (bx - ax).abs().max(2.0);
        let rh = (by - ay).abs().max(2.0);
        match ann.kind {
            ToolKind::Blur => {
                // Real block-pixelated mosaic is rendered live in `preview_pixels`;
                // draw a crisp tactile reticle border so redaction bounds stay unmistakable.
                let rim = if is_active {
                    p.accent.alpha(0.92)
                } else {
                    Color::WHITE.alpha(0.38)
                };
                let t = if is_active { 1.5 } else { 1.0 };
                shape = shape.rect([x0, y0, rw, t], rim);
                shape = shape.rect([x0, y0 + rh - t, rw, t], rim);
                shape = shape.rect([x0, y0, t, rh], rim);
                shape = shape.rect([x0 + rw - t, y0, t, rh], rim);
                // Subtle machined corner ticks on active blur drags
                if is_active && rw >= 14.0 && rh >= 14.0 {
                    let tick = 6.0_f32.min(rw * 0.25).min(rh * 0.25);
                    let ct = 2.0;
                    let c = Color::WHITE.alpha(0.92);
                    shape = shape.rect([x0, y0, tick, ct], c);
                    shape = shape.rect([x0, y0, ct, tick], c);
                    shape = shape.rect([x0 + rw - tick, y0, tick, ct], c);
                    shape = shape.rect([x0 + rw - ct, y0, ct, tick], c);
                    shape = shape.rect([x0, y0 + rh - ct, tick, ct], c);
                    shape = shape.rect([x0, y0 + rh - tick, ct, tick], c);
                    shape = shape.rect([x0 + rw - tick, y0 + rh - ct, tick, ct], c);
                    shape = shape.rect([x0 + rw - ct, y0 + rh - tick, ct, tick], c);
                }
            }
            ToolKind::Highlight => {
                shape = shape.rect([x0, y0, rw, rh], p.amber.alpha(0.36));
            }
            ToolKind::Rect => {
                let c = Color::WHITE.alpha(0.92);
                let t = 2.5;
                shape = shape.rect([x0, y0, rw, t], c);
                shape = shape.rect([x0, y0 + rh - t, rw, t], c);
                shape = shape.rect([x0, y0, t, rh], c);
                shape = shape.rect([x0 + rw - t, y0, t, rh], c);
            }
            ToolKind::Arrow => {
                let c = p.accent;
                shape = shape.line([ax, ay], [bx, by], 3.5, LineCap::Round, c);
                let dx = bx - ax;
                let dy = by - ay;
                let len = (dx * dx + dy * dy).sqrt();
                if len > 6.0 {
                    let ux = dx / len;
                    let uy = dy / len;
                    let head = 16.0_f32.min(len * 0.45);
                    let px = -uy;
                    let py = ux;
                    let l = [
                        bx - ux * head + px * head * 0.52,
                        by - uy * head + py * head * 0.52,
                    ];
                    let r = [
                        bx - ux * head - px * head * 0.52,
                        by - uy * head - py * head * 0.52,
                    ];
                    shape = shape.line([bx, by], l, 3.5, LineCap::Round, c);
                    shape = shape.line([bx, by], r, 3.5, LineCap::Round, c);
                }
            }
        }
    }
    shape
}

fn tool_button(tool: ToolKind, active: bool, p: Palette, ty: TypeScale) -> El {
    let fg = if active { p.text } else { p.text_secondary };
    let ic = if active { p.accent } else { p.text_muted };
    let icon = match tool {
        ToolKind::Arrow => icon_arrow_tool(13.0, ic),
        ToolKind::Rect => icon_box_tool(13.0, ic),
        ToolKind::Blur => icon_blur_tool(13.0, ic),
        ToolKind::Highlight => icon_highlight_tool(13.0, ic),
    };
    let mut b = row()
        .key(tool.as_str())
        .role("button")
        .label(tool.label())
        .h(26.0)
        .px(10.0)
        .gap(6.0)
        .center()
        .radius(5.0)
        .continuous_corners()
        .press_scale(0.97)
        .motion(SPRING_SNAPPY)
        .on_press(move |s: &mut InboxState, tx: &mut Tx| {
            if let Some(ann) = &mut s.annotating
                && ann.tool != tool
            {
                ann.tool = tool;
                trigger(tx, TactileCue::Tick);
            }
        });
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
    b.child(icon).child(text(tool.label()).font(ty.label).color(fg))
}

pub fn annotate_view(s: &InboxState, leading_inset: f32) -> El {
    let p = s.theme.palette();
    let ty = TypeScale::for_font(s.store.font);
    let Some(ann) = &s.annotating else {
        return el();
    };
    let (sw, sh) = ann.stage_size;
    let side_w = (leading_inset + 84.0).max(160.0);

    let tool_strip = seg_group(
        row()
            .child(tool_button(ToolKind::Arrow, ann.tool == ToolKind::Arrow, p, ty))
            .child(tool_button(ToolKind::Rect, ann.tool == ToolKind::Rect, p, ty))
            .child(tool_button(ToolKind::Blur, ann.tool == ToolKind::Blur, p, ty))
            .child(tool_button(ToolKind::Highlight, ann.tool == ToolKind::Highlight, p, ty)),
        p,
    );

    let hdr_hover = if s.theme == ThemePreset::MatteClay {
        Color::WHITE.alpha(0.14)
    } else {
        p.surface
    };

    let toolbar = row()
        .key("ann-toolbar")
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
                        .key("ann-back")
                        .role("button")
                        .h(28.0)
                        .px(9.0)
                        .gap(6.0)
                        .center()
                        .radius(R_CTRL)
                        .continuous_corners()
                        .hover(hdr_hover)
                        .on_press(|s: &mut InboxState| s.annotating = None)
                        .child(icon_arrow_left(13.0, p.header_muted))
                        .child(text("Back").font(ty.label).color(p.header_muted)),
                ),
        )
        .child(row().grow(1.0).center().child(tool_strip))
        .child(
            row()
                .w(side_w)
                .justify_end()
                .center_y()
                .gap(4.0)
                .child(
                    row()
                        .key("ann-undo")
                        .role("button")
                        .h(28.0)
                        .px(9.0)
                        .gap(5.0)
                        .center()
                        .radius(R_CTRL)
                        .continuous_corners()
                        .hover(hdr_hover)
                        .on_press(|s: &mut InboxState, tx: &mut Tx| {
                            if let Some(a) = &mut s.annotating
                                && a.undo_last()
                            {
                                trigger(tx, TactileCue::Tick);
                            }
                        })
                        .child(icon_undo(12.5, p.header_muted))
                        .child(text("Undo").font(ty.label).color(p.header_muted)),
                )
                .child(
                    row()
                        .key("ann-clear")
                        .role("button")
                        .h(28.0)
                        .px(9.0)
                        .gap(5.0)
                        .center()
                        .radius(R_CTRL)
                        .continuous_corners()
                        .hover(hdr_hover)
                        .on_press(|s: &mut InboxState, tx: &mut Tx| {
                            if let Some(a) = &mut s.annotating
                                && a.clear_all()
                            {
                                trigger(tx, TactileCue::Tick);
                            }
                        })
                        .child(icon_trash(12.5, p.header_muted))
                        .child(text("Clear").font(ty.label).color(p.header_muted)),
                ),
        );

    let shape = draw_annotations_shape(&ann.annotations, ann.active_drag.as_ref(), sw, sh, p);

    let draw_layer = canvas(shape)
        .key("ann-canvas")
        .size(sw, sh)
        .cursor(Cursor::Crosshair)
        .on_drag(move |s: &mut InboxState, d, tx| {
            tx.instant();
            let Some(a) = &mut s.annotating else { return };
            let nx0 = (d.start_x / sw.max(1.0)).clamp(0.0, 1.0);
            let ny0 = (d.start_y / sh.max(1.0)).clamp(0.0, 1.0);
            let nx1 = (d.x / sw.max(1.0)).clamp(0.0, 1.0);
            let ny1 = (d.y / sh.max(1.0)).clamp(0.0, 1.0);
            match d.phase {
                Phase::Down | Phase::Move => {
                    let is_blur = a.tool == ToolKind::Blur;
                    a.active_drag = Some(Annotation {
                        kind: a.tool,
                        x0: nx0,
                        y0: ny0,
                        x1: nx1,
                        y1: ny1,
                    });
                    if is_blur {
                        a.refresh_blur_preview();
                    }
                }
                Phase::Up => {
                    let is_blur = a.tool == ToolKind::Blur;
                    let committed =
                        !d.cancelled() && ((nx1 - nx0).abs() > 0.01 || (ny1 - ny0).abs() > 0.01);
                    if committed {
                        a.annotations.push(Annotation {
                            kind: a.tool,
                            x0: nx0,
                            y0: ny0,
                            x1: nx1,
                            y1: ny1,
                        });
                        trigger(tx, TactileCue::Tick);
                    }
                    a.active_drag = None;
                    if is_blur {
                        a.refresh_blur_preview();
                    }
                }
            }
        });

    let stage = col()
        .key("ann-stage-wrap")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .padding(16.0)
        .child(
            el().key("ann-stage")
                .size(sw, sh)
                .radius(R_CARD)
                .continuous_corners()
                .clip_rounded(R_CARD)
                .border_gradient(1.0, p.border_top, p.border_bot)
                .fill(Color::BLACK)
                .child(el().w_full().h_full().pixels_fit(&ann.preview_pixels, SurfaceFit::Fill))
                .child(draw_layer.absolute(0.0, 0.0)),
        );

    let note_input = text_input(&ann.note, ty.body)
        .key("ann-note-input")
        .label("Note")
        .single_line()
        .w_full()
        .shrink()
        .min_w(0.0)
        .color(p.text)
        .placeholder("Add a note (optional)...", p.text_muted)
        .on_edit(|s: &mut InboxState| &mut s.annotating.as_mut().unwrap().note)
        .on_input_key(|s: &mut InboxState, ev: &KeyEvent, _| {
            if ev.key == Key::Escape {
                s.annotating = None;
                return true;
            }
            false
        })
        .on_submit(|s: &mut InboxState, tx: &mut Tx| {
            save_annotations_and_copy(s, tx);
        });

    let add_todo_on = ann.add_to_todo || !ann.note.text.trim().is_empty();
    let todo_check = el()
        .size(15.0, 15.0)
        .radius(4.0)
        .continuous_corners()
        .center()
        .fill(if add_todo_on { p.check_fill } else { Color::TRANSPARENT })
        .border(1.25, if add_todo_on { p.check_fill } else { p.border_strong })
        .children(add_todo_on.then(|| icon_check(9.5, p.check_ink)));

    let footer = row()
        .key("ann-footer")
        .w_full()
        .px(16.0)
        .py(11.0)
        .gap(10.0)
        .center_y()
        .fill(p.panel_top)
        .child(
            row()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .h(32.0)
                .px(11.0)
                .center_y()
                .radius(R_CTRL)
                .continuous_corners()
                .fill(p.well)
                .border(1.0, p.border_strong)
                .box_shadow(inset_recess(p))
                .child(note_input),
        )
        .child(
            row()
                .key("ann-todo-toggle")
                .role("checkbox")
                .checked(add_todo_on)
                .h(32.0)
                .px(10.0)
                .gap(7.0)
                .center_y()
                .radius(R_CTRL)
                .continuous_corners()
                .hover(p.surface)
                .press_scale(0.97)
                .on_press(|s: &mut InboxState| {
                    if let Some(a) = &mut s.annotating {
                        a.add_to_todo = !a.add_to_todo;
                    }
                })
                .child(todo_check)
                .child(text("To-Do").font(ty.label).color(p.text_secondary)),
        )
        .child(style_primary_btn(
            row()
                .key("ann-save")
                .role("button")
                .h(32.0)
                .px(14.0)
                .center()
                .press_scale(0.97)
                .on_press(|s: &mut InboxState, tx: &mut Tx| {
                    save_annotations_and_copy(s, tx);
                })
                .child(text("Save & Copy").font(ty.label).color(p.primary_text)),
            p,
        ));

    let content = col()
        .key("annotate-root")
        .w_full()
        .h_full()
        .child(toolbar)
        .child(header_divider(s.theme, p))
        .child(stage)
        .child(h_seam(p))
        .child(footer);

    el().w_full()
        .h_full()
        .fill(p.bg_bot)
        .gradient(p.bg_top, p.bg_bot)
        .child(grain_overlay(p))
        .child(content)
}
