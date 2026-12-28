//! Crisp, optically balanced 16×16 GPU vector icons for Blurb.
//!
//! Built directly on Rune `Shape` / `Path` primitives with uniform round-cap,
//! round-join strokes so every icon stays razor-sharp at 1× and 2× Retina
//! without bitmap blur or off-center Unicode glyph baselines.

use std::f32::consts::TAU;

use rune::{Color, El, LineCap, Path, Shape, canvas};

fn icon_canvas(size: f32, shape: Shape) -> El {
    canvas(shape).size(size, size)
}

#[inline]
fn s(v: f32, size: f32) -> f32 {
    v * (size / 16.0)
}

#[inline]
fn p(x: f32, y: f32, size: f32) -> [f32; 2] {
    [s(x, size), s(y, size)]
}

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32, size: f32) -> Path {
    let r = r.min(w * 0.5).min(h * 0.5);
    Path::new()
        .move_to(p(x + r, y, size))
        .line_to(p(x + w - r, y, size))
        .quad_to(p(x + w, y, size), p(x + w, y + r, size))
        .line_to(p(x + w, y + h - r, size))
        .quad_to(p(x + w, y + h, size), p(x + w - r, y + h, size))
        .line_to(p(x + r, y + h, size))
        .quad_to(p(x, y + h, size), p(x, y + h - r, size))
        .line_to(p(x, y + r, size))
        .quad_to(p(x, y, size), p(x + r, y, size))
        .close()
}

/// Optical dead-center `×` close icon (replaces off-baseline text `×`).
pub fn icon_close(size: f32, color: Color) -> El {
    let sw = (size * 0.125).clamp(1.3, 1.7);
    let shape = Shape::new()
        .line(p(4.2, 4.2, size), p(11.8, 11.8, size), sw, LineCap::Round, color)
        .line(p(11.8, 4.2, size), p(4.2, 11.8, size), sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Crisp vector checkmark for checkboxes and To-Do toggles.
pub fn icon_check(size: f32, color: Color) -> El {
    let sw = (size * 0.16).clamp(1.4, 2.0);
    let path = Path::new()
        .move_to(p(3.2, 8.4, size))
        .line_to(p(6.5, 11.6, size))
        .line_to(p(12.8, 4.6, size));
    let shape = Shape::new().stroke_path(&path, sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Clean `+` icon for quick-add and To-Do promotion.
pub fn icon_plus(size: f32, color: Color) -> El {
    let sw = (size * 0.115).clamp(1.3, 1.7);
    let shape = Shape::new()
        .line(p(8.0, 3.2, size), p(8.0, 12.8, size), sw, LineCap::Round, color)
        .line(p(3.2, 8.0, size), p(12.8, 8.0, size), sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Clean `←` left arrow for Back buttons.
pub fn icon_arrow_left(size: f32, color: Color) -> El {
    let sw = (size * 0.11).clamp(1.3, 1.65);
    let head = Path::new()
        .move_to(p(7.2, 3.8, size))
        .line_to(p(3.0, 8.0, size))
        .line_to(p(7.2, 12.2, size));
    let shape = Shape::new()
        .line(p(13.0, 8.0, size), p(3.4, 8.0, size), sw, LineCap::Round, color)
        .stroke_path(&head, sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Viewfinder aperture icon for Snap / Capture buttons.
pub fn icon_camera(size: f32, color: Color) -> El {
    let sw = (size * 0.105).clamp(1.3, 1.65);
    let frame = rounded_rect_path(2.2, 3.2, 11.6, 9.6, 2.4, size);
    let lens = Path::arc(p(8.0, 8.0, size), s(2.4, size), 0.0, TAU);
    let shape = Shape::new()
        .stroke_path(&frame, sw, LineCap::Round, color)
        .stroke_path(&lens, sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Horizontal sliders icon (Settings / General).
pub fn icon_sliders(size: f32, color: Color) -> El {
    let sw = (size * 0.105).clamp(1.25, 1.6);
    let k1 = Path::arc(p(5.8, 4.4, size), s(1.5, size), 0.0, TAU);
    let k2 = Path::arc(p(10.6, 8.0, size), s(1.5, size), 0.0, TAU);
    let k3 = Path::arc(p(6.6, 11.6, size), s(1.5, size), 0.0, TAU);
    let shape = Shape::new()
        .line(p(2.2, 4.4, size), p(4.0, 4.4, size), sw, LineCap::Round, color)
        .line(p(7.6, 4.4, size), p(13.8, 4.4, size), sw, LineCap::Round, color)
        .line(p(2.2, 8.0, size), p(8.8, 8.0, size), sw, LineCap::Round, color)
        .line(p(12.4, 8.0, size), p(13.8, 8.0, size), sw, LineCap::Round, color)
        .line(p(2.2, 11.6, size), p(4.8, 11.6, size), sw, LineCap::Round, color)
        .line(p(8.4, 11.6, size), p(13.8, 11.6, size), sw, LineCap::Round, color)
        .stroke_path(&k1, sw, LineCap::Round, color)
        .stroke_path(&k2, sw, LineCap::Round, color)
        .stroke_path(&k3, sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Layered surface swatch icon (Settings → Appearance).
pub fn icon_appearance(size: f32, color: Color) -> El {
    let sw = (size * 0.105).clamp(1.25, 1.6);
    let top = Path::new()
        .move_to(p(8.0, 2.2, size))
        .line_to(p(13.8, 5.4, size))
        .line_to(p(8.0, 8.6, size))
        .line_to(p(2.2, 5.4, size))
        .close();
    let mid = Path::new()
        .move_to(p(2.4, 8.4, size))
        .line_to(p(8.0, 11.4, size))
        .line_to(p(13.6, 8.4, size));
    let bot = Path::new()
        .move_to(p(2.4, 11.2, size))
        .line_to(p(8.0, 14.2, size))
        .line_to(p(13.6, 11.2, size));
    let shape = Shape::new()
        .stroke_path(&top, sw, LineCap::Round, color)
        .stroke_path(&mid, sw, LineCap::Round, color)
        .stroke_path(&bot, sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Clean macOS folder outline (Settings → Storage).
pub fn icon_folder(size: f32, color: Color) -> El {
    let sw = (size * 0.105).clamp(1.25, 1.6);
    let path = Path::new()
        .move_to(p(2.2, 4.4, size))
        .quad_to(p(2.2, 3.0, size), p(3.6, 3.0, size))
        .line_to(p(6.4, 3.0, size))
        .line_to(p(7.8, 4.8, size))
        .line_to(p(12.4, 4.8, size))
        .quad_to(p(13.8, 4.8, size), p(13.8, 6.2, size))
        .line_to(p(13.8, 11.6, size))
        .quad_to(p(13.8, 13.0, size), p(12.4, 13.0, size))
        .line_to(p(3.6, 13.0, size))
        .quad_to(p(2.2, 13.0, size), p(2.2, 11.6, size))
        .close();
    let shape = Shape::new().stroke_path(&path, sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Keyboard / keycap icon (Settings → Shortcuts).
pub fn icon_keyboard(size: f32, color: Color) -> El {
    let sw = (size * 0.105).clamp(1.25, 1.6);
    let body = rounded_rect_path(1.8, 3.6, 12.4, 8.8, 2.0, size);
    let shape = Shape::new()
        .stroke_path(&body, sw, LineCap::Round, color)
        .line(p(4.4, 6.6, size), p(5.4, 6.6, size), sw, LineCap::Round, color)
        .line(p(7.5, 6.6, size), p(8.5, 6.6, size), sw, LineCap::Round, color)
        .line(p(10.6, 6.6, size), p(11.6, 6.6, size), sw, LineCap::Round, color)
        .line(p(5.2, 9.6, size), p(10.8, 9.6, size), sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Terminal prompt icon (Settings → Integrations / MCP).
pub fn icon_terminal(size: f32, color: Color) -> El {
    let sw = (size * 0.105).clamp(1.25, 1.6);
    let frame = rounded_rect_path(2.0, 2.8, 12.0, 10.4, 2.2, size);
    let chev = Path::new()
        .move_to(p(4.6, 6.0, size))
        .line_to(p(7.0, 8.0, size))
        .line_to(p(4.6, 10.0, size));
    let shape = Shape::new()
        .stroke_path(&frame, sw, LineCap::Round, color)
        .stroke_path(&chev, sw, LineCap::Round, color)
        .line(p(8.6, 10.0, size), p(11.4, 10.0, size), sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Copy icon (stacked cards).
pub fn icon_copy(size: f32, color: Color) -> El {
    let sw = (size * 0.105).clamp(1.25, 1.55);
    let front = rounded_rect_path(5.4, 5.4, 8.2, 8.2, 1.6, size);
    let back = Path::new()
        .move_to(p(3.8, 10.6, size))
        .line_to(p(3.4, 10.6, size))
        .quad_to(p(2.4, 10.6, size), p(2.4, 9.6, size))
        .line_to(p(2.4, 3.6, size))
        .quad_to(p(2.4, 2.4, size), p(3.6, 2.4, size))
        .line_to(p(9.6, 2.4, size))
        .quad_to(p(10.6, 2.4, size), p(10.6, 3.4, size))
        .line_to(p(10.6, 3.8, size));
    let shape = Shape::new()
        .stroke_path(&back, sw, LineCap::Round, color)
        .stroke_path(&front, sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Minimal pencil icon for Edit / Annotate.
pub fn icon_pencil(size: f32, color: Color) -> El {
    let sw = (size * 0.105).clamp(1.25, 1.55);
    let body = Path::new()
        .move_to(p(10.8, 2.6, size))
        .line_to(p(13.4, 5.2, size))
        .line_to(p(5.6, 13.0, size))
        .line_to(p(2.6, 13.4, size))
        .line_to(p(3.0, 10.4, size))
        .close();
    let shape = Shape::new().stroke_path(&body, sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Arrow annotation tool (`↗`).
pub fn icon_arrow_tool(size: f32, color: Color) -> El {
    let sw = (size * 0.115).clamp(1.3, 1.7);
    let head = Path::new()
        .move_to(p(6.4, 3.4, size))
        .line_to(p(12.6, 3.4, size))
        .line_to(p(12.6, 9.6, size));
    let shape = Shape::new()
        .line(p(3.4, 12.6, size), p(12.2, 3.8, size), sw, LineCap::Round, color)
        .stroke_path(&head, sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Box annotation tool (crisp rounded square).
pub fn icon_box_tool(size: f32, color: Color) -> El {
    let sw = (size * 0.11).clamp(1.3, 1.65);
    let rect = rounded_rect_path(2.6, 2.6, 10.8, 10.8, 2.0, size);
    icon_canvas(size, Shape::new().stroke_path(&rect, sw, LineCap::Round, color))
}

/// Privacy blur tool (clean 3×3 pixel grid).
pub fn icon_blur_tool(size: f32, color: Color) -> El {
    let mut shape = Shape::new();
    let d = s(2.2, size);
    let coords = [3.0, 6.9, 10.8];
    for (ri, &y) in coords.iter().enumerate() {
        for (ci, &x) in coords.iter().enumerate() {
            let alpha = if (ri + ci) % 2 == 0 { 1.0 } else { 0.42 };
            shape = shape.rect([s(x, size), s(y, size), d, d], color.alpha(alpha));
        }
    }
    icon_canvas(size, shape)
}

/// Highlight tool (clean angled highlight bar).
pub fn icon_highlight_tool(size: f32, color: Color) -> El {
    let sw = (size * 0.11).clamp(1.3, 1.65);
    let shape = Shape::new()
        .line(p(3.0, 12.6, size), p(13.0, 12.6, size), sw, LineCap::Round, color)
        .line(p(4.4, 9.2, size), p(10.6, 3.0, size), sw * 1.1, LineCap::Round, color)
        .line(p(7.2, 10.4, size), p(12.4, 5.2, size), sw * 1.1, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Undo icon (curved left arrow).
pub fn icon_undo(size: f32, color: Color) -> El {
    let sw = (size * 0.11).clamp(1.25, 1.6);
    let head = Path::new()
        .move_to(p(5.8, 3.2, size))
        .line_to(p(2.8, 6.0, size))
        .line_to(p(5.8, 8.8, size));
    let arc = Path::new()
        .move_to(p(3.2, 6.0, size))
        .line_to(p(9.4, 6.0, size))
        .quad_to(p(13.2, 6.0, size), p(13.2, 9.2, size))
        .quad_to(p(13.2, 12.4, size), p(9.4, 12.4, size))
        .line_to(p(6.4, 12.4, size));
    let shape = Shape::new()
        .stroke_path(&arc, sw, LineCap::Round, color)
        .stroke_path(&head, sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Minimal trash / clear icon.
pub fn icon_trash(size: f32, color: Color) -> El {
    let sw = (size * 0.105).clamp(1.25, 1.55);
    let bin = Path::new()
        .move_to(p(4.0, 5.2, size))
        .line_to(p(4.8, 12.8, size))
        .quad_to(p(5.0, 13.6, size), p(5.8, 13.6, size))
        .line_to(p(10.2, 13.6, size))
        .quad_to(p(11.0, 13.6, size), p(11.2, 12.8, size))
        .line_to(p(12.0, 5.2, size));
    let shape = Shape::new()
        .line(p(2.6, 5.2, size), p(13.4, 5.2, size), sw, LineCap::Round, color)
        .line(p(6.2, 3.0, size), p(9.8, 3.0, size), sw, LineCap::Round, color)
        .stroke_path(&bin, sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Crisp play triangle for the live Preview button.
pub fn icon_play(size: f32, color: Color) -> El {
    let tri = Path::new()
        .move_to(p(4.6, 3.2, size))
        .line_to(p(12.6, 8.0, size))
        .line_to(p(4.6, 12.8, size))
        .close();
    icon_canvas(size, Shape::new().fill_path(&tri, color))
}

/// Crisp reset / counter-clockwise refresh icon.
pub fn icon_reset(size: f32, color: Color) -> El {
    let sw = (size * 0.11).clamp(1.25, 1.55);
    let arc = Path::arc(p(8.0, 8.0, size), s(4.8, size), -2.4, 2.2);
    let head = Path::new()
        .move_to(p(3.2, 3.2, size))
        .line_to(p(3.8, 6.2, size))
        .line_to(p(6.8, 5.6, size));
    let shape = Shape::new()
        .stroke_path(&arc, sw, LineCap::Round, color)
        .stroke_path(&head, sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Crisp angled pushpin icon for Pinned Floating Snaps.
pub fn icon_pin(size: f32, color: Color) -> El {
    let sw = (size * 0.11).clamp(1.25, 1.55);
    let head = Path::new()
        .move_to(p(9.2, 2.4, size))
        .line_to(p(13.6, 6.8, size))
        .line_to(p(11.6, 8.8, size))
        .line_to(p(11.2, 11.0, size))
        .line_to(p(5.0, 4.8, size))
        .line_to(p(7.2, 4.4, size))
        .close();
    let shape = Shape::new()
        .stroke_path(&head, sw, LineCap::Round, color)
        .line(p(7.8, 8.2, size), p(2.8, 13.2, size), sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Clean half-filled opacity circle for floating snap translucency control.
pub fn icon_opacity(size: f32, color: Color) -> El {
    let sw = (size * 0.11).clamp(1.25, 1.55);
    let ring = Path::arc(p(8.0, 8.0, size), s(5.2, size), 0.0, TAU);
    let half = Path::arc(
        p(8.0, 8.0, size),
        s(3.4, size),
        -std::f32::consts::FRAC_PI_2,
        std::f32::consts::PI,
    )
    .close();
    let shape = Shape::new()
        .stroke_path(&ring, sw, LineCap::Round, color)
        .fill_path(&half, color.alpha(0.75));
    icon_canvas(size, shape)
}

/// Minimal laboratory flask icon (Settings → Experimental).
pub fn icon_flask(size: f32, color: Color) -> El {
    let sw = (size * 0.105).clamp(1.25, 1.6);
    let body = Path::new()
        .move_to(p(6.4, 2.4, size))
        .line_to(p(6.4, 6.2, size))
        .line_to(p(3.1, 12.1, size))
        .quad_to(p(2.5, 13.4, size), p(4.0, 13.4, size))
        .line_to(p(12.0, 13.4, size))
        .quad_to(p(13.5, 13.4, size), p(12.9, 12.1, size))
        .line_to(p(9.6, 6.2, size))
        .line_to(p(9.6, 2.4, size));
    let shape = Shape::new()
        .line(p(5.4, 2.4, size), p(10.6, 2.4, size), sw, LineCap::Round, color)
        .stroke_path(&body, sw, LineCap::Round, color)
        .line(p(4.7, 10.2, size), p(11.3, 10.2, size), sw, LineCap::Round, color);
    icon_canvas(size, shape)
}

/// Crisp magnifying glass icon for Settings search.
pub fn icon_search(size: f32, color: Color) -> El {
    let sw = (size * 0.11).clamp(1.25, 1.6);
    let lens = Path::arc(p(6.9, 6.9, size), s(4.2, size), 0.0, TAU);
    let shape = Shape::new()
        .stroke_path(&lens, sw, LineCap::Round, color)
        .line(p(10.0, 10.0, size), p(13.4, 13.4, size), sw, LineCap::Round, color);
    icon_canvas(size, shape)
}
