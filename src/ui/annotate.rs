//! Clean, minimalist Annotation & Privacy Blur Studio.

use rune::{
    Color, Cursor, El, Key, KeyEvent, LineCap, Phase, Pixels, Shape, SurfaceFit, TextEdit,
    TextStyle, Tx, canvas, col, el, row, spacer, text, text_input,
};

use crate::store::{Annotation, ToolKind};
use crate::ui::InboxState;
use crate::ui::theme::{
    Palette, R_CARD, R_CTRL, SPRING_SNAPPY, font_body, font_label, h_seam, v_seam,
};

pub struct AnnotateSession {
    pub item_id: u64,
    pub tool: ToolKind,
    pub annotations: Vec<Annotation>,
    pub active_drag: Option<Annotation>,
    pub preview_pixels: Pixels,
    pub note: TextEdit,
    pub add_to_todo: bool,
    pub stage_size: (f32, f32),
}

fn tool_label(tool: ToolKind) -> &'static str {
    match tool {
        ToolKind::Arrow => "Arrow",
        ToolKind::Rect => "Box",
        ToolKind::Blur => "Blur",
        ToolKind::Highlight => "Highlight",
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
    let all = anns.iter().chain(active.into_iter());
    for ann in all {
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
                shape = shape.rect([x0, y0, rw, rh], Color::BLACK.alpha(0.84));
                shape = shape.rect([x0, y0, rw, 1.5], Color::WHITE.alpha(0.55));
                shape = shape.rect([x0, y0 + rh - 1.5, rw, 1.5], Color::WHITE.alpha(0.55));
                shape = shape.rect([x0, y0, 1.5, rh], Color::WHITE.alpha(0.55));
                shape = shape.rect([x0 + rw - 1.5, y0, 1.5, rh], Color::WHITE.alpha(0.55));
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

fn tool_button(tool: ToolKind, active: bool, p: Palette) -> El {
    let label = tool_label(tool);
    row()
        .key(tool.as_str())
        .role("button")
        .label(label)
        .h(25.0)
        .px(10.0)
        .center()
        .radius(R_CTRL - 1.0)
        .fill(if active { p.panel } else { Color::TRANSPARENT })
        .hover(if active { p.panel } else { p.surface_hover })
        .border(1.0, if active { p.border_strong } else { Color::TRANSPARENT })
        .press_scale(0.97)
        .motion(SPRING_SNAPPY)
        .on_press(move |s: &mut InboxState| {
            if let Some(ann) = &mut s.annotating {
                ann.tool = tool;
            }
        })
        .child(
            text(label)
                .font(font_label())
                .color(if active { p.text } else { p.text_secondary }),
        )
}

pub fn annotate_view(s: &InboxState, leading_inset: f32) -> El {
    let p = s.theme.palette();
    let Some(ann) = &s.annotating else {
        return el();
    };
    let (sw, sh) = ann.stage_size;

    let left_pad = if leading_inset > 0.0 {
        leading_inset + 14.0
    } else {
        16.0
    };

    let tool_strip = row()
        .padding(2.0)
        .gap(2.0)
        .radius(R_CTRL)
        .fill(p.well)
        .border(1.0, p.border)
        .child(tool_button(ToolKind::Arrow, ann.tool == ToolKind::Arrow, p))
        .child(tool_button(ToolKind::Rect, ann.tool == ToolKind::Rect, p))
        .child(tool_button(ToolKind::Blur, ann.tool == ToolKind::Blur, p))
        .child(tool_button(ToolKind::Highlight, ann.tool == ToolKind::Highlight, p));

    let toolbar = row()
        .key("ann-toolbar")
        .w_full()
        .h(46.0)
        .pl(left_pad)
        .pr(16.0)
        .gap(10.0)
        .center_y()
        .fill(p.panel)
        .window_drag()
        .child(
            row()
                .key("ann-back")
                .role("button")
                .h(26.0)
                .px(9.0)
                .center()
                .radius(R_CTRL)
                .hover(p.surface)
                .on_press(|s: &mut InboxState| s.annotating = None)
                .child(text("← Back").font(font_label()).color(p.text_secondary)),
        )
        .child(v_seam(p, 16.0))
        .child(tool_strip)
        .child(spacer())
        .child(
            row()
                .key("ann-undo")
                .role("button")
                .h(26.0)
                .px(9.0)
                .center()
                .radius(R_CTRL)
                .hover(p.surface)
                .on_press(|s: &mut InboxState| {
                    if let Some(a) = &mut s.annotating {
                        a.annotations.pop();
                    }
                })
                .child(text("Undo").font(font_label()).color(p.text_secondary)),
        )
        .child(
            row()
                .key("ann-clear")
                .role("button")
                .h(26.0)
                .px(9.0)
                .center()
                .radius(R_CTRL)
                .hover(p.surface)
                .on_press(|s: &mut InboxState| {
                    if let Some(a) = &mut s.annotating {
                        a.annotations.clear();
                    }
                })
                .child(text("Clear").font(font_label()).color(p.text_secondary)),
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
                    a.active_drag = Some(Annotation {
                        kind: a.tool,
                        x0: nx0,
                        y0: ny0,
                        x1: nx1,
                        y1: ny1,
                    });
                }
                Phase::Up => {
                    if !d.cancelled() && ((nx1 - nx0).abs() > 0.01 || (ny1 - ny0).abs() > 0.01) {
                        a.annotations.push(Annotation {
                            kind: a.tool,
                            x0: nx0,
                            y0: ny0,
                            x1: nx1,
                            y1: ny1,
                        });
                    }
                    a.active_drag = None;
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
                .clip_rounded(R_CARD)
                .border(1.0, p.border_strong)
                .fill(Color::BLACK)
                .child(el().w_full().h_full().pixels_fit(&ann.preview_pixels, SurfaceFit::Fill))
                .child(draw_layer.absolute(0.0, 0.0)),
        );

    let note_input = text_input(&ann.note, font_body())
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
            crate::ui::save_annotations_and_copy(s, tx);
        });

    let add_todo_on = ann.add_to_todo || !ann.note.text.trim().is_empty();
    let todo_check = el()
        .size(14.0, 14.0)
        .radius(3.5)
        .center()
        .fill(if add_todo_on { p.accent } else { Color::TRANSPARENT })
        .border(1.25, if add_todo_on { p.accent } else { p.border_strong })
        .children(add_todo_on.then(|| {
            text("✓")
                .font(TextStyle::new(9.5, 750.0))
                .color(Color::WHITE)
        }));

    let footer = row()
        .key("ann-footer")
        .w_full()
        .px(16.0)
        .py(11.0)
        .gap(10.0)
        .center_y()
        .fill(p.panel)
        .child(
            row()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .h(32.0)
                .px(10.0)
                .center_y()
                .radius(R_CTRL)
                .fill(p.bg)
                .border(1.0, p.border_strong)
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
                .hover(p.surface)
                .press_scale(0.97)
                .on_press(|s: &mut InboxState| {
                    if let Some(a) = &mut s.annotating {
                        a.add_to_todo = !a.add_to_todo;
                    }
                })
                .child(todo_check)
                .child(text("To-Do").font(font_label()).color(p.text_secondary)),
        )
        .child(
            row()
                .key("ann-save")
                .role("button")
                .h(32.0)
                .px(14.0)
                .center()
                .radius(R_CTRL)
                .fill(p.accent)
                .hover(p.accent.alpha(0.90))
                .press_scale(0.97)
                .on_press(|s: &mut InboxState, tx: &mut Tx| {
                    crate::ui::save_annotations_and_copy(s, tx);
                })
                .child(text("Save & Copy").font(font_label()).color(Color::WHITE)),
        );

    col()
        .key("annotate-root")
        .w_full()
        .h_full()
        .fill(p.bg)
        .child(toolbar)
        .child(h_seam(p))
        .child(stage)
        .child(h_seam(p))
        .child(footer)
}
