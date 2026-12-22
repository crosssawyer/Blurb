//! Pure cross-platform RGBA8 image processing: fast box-filter thumbnails,
//! irreversible privacy redaction, anti-aliased annotation baking, and
//! 24-byte PNG header inspection.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use crate::model::{Annotation, ToolKind};

/// Raw straight-alpha sRGB RGBA8 buffer.
#[derive(Clone)]
pub struct RgbaBuffer {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl RgbaBuffer {
    pub fn from_png_bytes(bytes: &[u8]) -> Result<Self, String> {
        let (width, height, data) = rune_image::png_rgba_bytes(bytes)
            .ok_or_else(|| "Failed to decode PNG image".to_owned())?;
        Ok(Self { width, height, data })
    }

    pub fn from_png_file(path: &Path) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|e| format!("Read {}: {e}", path.display()))?;
        Self::from_png_bytes(&bytes)
    }

    pub fn encode_png(&self) -> Result<Vec<u8>, String> {
        rune_image::encode_png_rgba8(self.width, self.height, &self.data)
            .map_err(|e| format!("PNG encode failed: {e}"))
    }

    /// Fast box-filter downscale using precomputed axis ranges and `u32` accumulators.
    pub fn thumbnail(&self, max_w: u32, max_h: u32) -> Self {
        if self.width <= max_w && self.height <= max_h {
            return self.clone();
        }
        let scale = (max_w as f32 / self.width as f32).min(max_h as f32 / self.height as f32);
        let inv_scale = 1.0 / scale;
        let tw = ((self.width as f32 * scale).round() as u32).max(1);
        let th = ((self.height as f32 * scale).round() as u32).max(1);

        let x_ranges: Vec<(usize, usize)> = (0..tw)
            .map(|tx| {
                let x0 = (tx as f32 * inv_scale) as u32;
                let x1 = (((tx + 1) as f32 * inv_scale).ceil() as u32)
                    .min(self.width)
                    .max(x0 + 1);
                (x0 as usize, x1 as usize)
            })
            .collect();

        let src_stride = (self.width as usize) * 4;
        let mut out = vec![0u8; (tw * th * 4) as usize];

        for ty in 0..th {
            let y0 = (ty as f32 * inv_scale) as u32;
            let y1 = (((ty + 1) as f32 * inv_scale).ceil() as u32)
                .min(self.height)
                .max(y0 + 1);
            let y0 = y0 as usize;
            let y1 = y1 as usize;
            let dy = (y1 - y0) as u32;
            let dst_row = (ty * tw * 4) as usize;

            for (tx, &(x0, x1)) in x_ranges.iter().enumerate() {
                let count = (dy * (x1 - x0) as u32).max(1);
                let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
                for sy in y0..y1 {
                    let row_start = sy * src_stride + x0 * 4;
                    let row_end = sy * src_stride + x1 * 4;
                    for px in self.data[row_start..row_end].chunks_exact(4) {
                        r += u32::from(px[0]);
                        g += u32::from(px[1]);
                        b += u32::from(px[2]);
                        a += u32::from(px[3]);
                    }
                }
                let o = dst_row + tx * 4;
                let half = count / 2;
                out[o] = ((r + half) / count) as u8;
                out[o + 1] = ((g + half) / count) as u8;
                out[o + 2] = ((b + half) / count) as u8;
                out[o + 3] = ((a + half) / count) as u8;
            }
        }
        Self { width: tw, height: th, data: out }
    }

    /// Renders all annotations & destructive privacy blurs onto a cloned buffer.
    ///
    /// Blur/Redact regions are irreversibly block-pixelated + dimmed so sensitive
    /// data is completely destroyed in exported PNGs.
    pub fn with_annotations(&self, annotations: &[Annotation]) -> Self {
        let mut out = self.clone();
        if annotations.is_empty() {
            return out;
        }
        let w = out.width as f32;
        let h = out.height as f32;
        let stroke_w = ((w.min(h) * 0.008).clamp(3.0, 9.0)).round();

        // Pass 1: Privacy blurs first so arrows/boxes stay sharp on top.
        for ann in annotations {
            if ann.kind == ToolKind::Blur {
                apply_blur_annotation(&mut out, ann);
            }
        }

        // Pass 2: Highlights, boxes, and anti-aliased arrows.
        for ann in annotations {
            match ann.kind {
                ToolKind::Blur => {}
                ToolKind::Highlight => {
                    let x0 = ((ann.x0.min(ann.x1) * w).round() as i32).clamp(0, out.width as i32);
                    let y0 = ((ann.y0.min(ann.y1) * h).round() as i32).clamp(0, out.height as i32);
                    let x1 = ((ann.x0.max(ann.x1) * w).round() as i32).clamp(0, out.width as i32);
                    let y1 = ((ann.y0.max(ann.y1) * h).round() as i32).clamp(0, out.height as i32);
                    fill_rect_alpha(&mut out, x0, y0, x1, y1, [255, 214, 64, 96]);
                }
                ToolKind::Rect => {
                    let x0 = (ann.x0.min(ann.x1) * w).round() as i32;
                    let y0 = (ann.y0.min(ann.y1) * h).round() as i32;
                    let x1 = (ann.x0.max(ann.x1) * w).round() as i32;
                    let y1 = (ann.y0.max(ann.y1) * h).round() as i32;
                    let t = stroke_w as i32;
                    let col = [235, 235, 238, 255];
                    fill_rect_alpha(&mut out, x0, y0, x1, y0 + t, col);
                    fill_rect_alpha(&mut out, x0, y1 - t, x1, y1, col);
                    fill_rect_alpha(&mut out, x0, y0, x0 + t, y1, col);
                    fill_rect_alpha(&mut out, x1 - t, y0, x1, y1, col);
                }
                ToolKind::Arrow => {
                    let ax = ann.x0 * w;
                    let ay = ann.y0 * h;
                    let bx = ann.x1 * w;
                    let by = ann.y1 * h;
                    let col = [201, 101, 58, 255];
                    draw_thick_line(&mut out, ax, ay, bx, by, stroke_w * 0.65, col);
                    let dx = bx - ax;
                    let dy = by - ay;
                    let len = (dx * dx + dy * dy).sqrt();
                    if len > 4.0 {
                        let ux = dx / len;
                        let uy = dy / len;
                        let head = (stroke_w * 4.2).min(len * 0.45);
                        let px = -uy;
                        let py = ux;
                        let left_x = bx - ux * head + px * head * 0.55;
                        let left_y = by - uy * head + py * head * 0.55;
                        let right_x = bx - ux * head - px * head * 0.55;
                        let right_y = by - uy * head - py * head * 0.55;
                        draw_thick_line(&mut out, bx, by, left_x, left_y, stroke_w * 0.65, col);
                        draw_thick_line(&mut out, bx, by, right_x, right_y, stroke_w * 0.65, col);
                    }
                }
            }
        }
        out
    }

    /// Applies only `ToolKind::Blur` regions (including an optional in-progress drag) onto a
    /// cloned buffer for real-time mosaic preview in Annotation Studio.
    pub fn with_live_blurs(
        &self,
        annotations: &[Annotation],
        active: Option<&Annotation>,
    ) -> Self {
        let mut out = self.clone();
        for ann in annotations.iter().chain(active.into_iter()) {
            if ann.kind == ToolKind::Blur {
                apply_blur_annotation(&mut out, ann);
            }
        }
        out
    }
}

fn apply_blur_annotation(buf: &mut RgbaBuffer, ann: &Annotation) {
    let w = buf.width as f32;
    let h = buf.height as f32;
    let x0 = ((ann.x0.min(ann.x1) * w).round() as i32).clamp(0, buf.width as i32);
    let y0 = ((ann.y0.min(ann.y1) * h).round() as i32).clamp(0, buf.height as i32);
    let x1 = ((ann.x0.max(ann.x1) * w).round() as i32).clamp(0, buf.width as i32);
    let y1 = ((ann.y0.max(ann.y1) * h).round() as i32).clamp(0, buf.height as i32);
    pixelate_rect(buf, x0 as u32, y0 as u32, x1 as u32, y1 as u32);
}

fn pixelate_rect(buf: &mut RgbaBuffer, x0: u32, y0: u32, x1: u32, y1: u32) {
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let block = (((x1 - x0).min(y1 - y0)) / 6).clamp(10, 22);
    let stride = (buf.width as usize) * 4;
    let mut by = y0;
    while by < y1 {
        let by_end = (by + block).min(y1);
        let mut bx = x0;
        while bx < x1 {
            let bx_end = (bx + block).min(x1);
            let count = ((by_end - by) * (bx_end - bx)).max(1);
            let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
            for py in by..by_end {
                let row_start = (py as usize) * stride + (bx as usize) * 4;
                let row_end = (py as usize) * stride + (bx_end as usize) * 4;
                for px in buf.data[row_start..row_end].chunks_exact(4) {
                    r += u32::from(px[0]);
                    g += u32::from(px[1]);
                    b += u32::from(px[2]);
                }
            }
            // Slightly dim redacted blocks so privacy masks read unmistakably.
            let avg = [
                ((r / count) * 85 / 100) as u8,
                ((g / count) * 85 / 100) as u8,
                ((b / count) * 85 / 100) as u8,
                255,
            ];
            for py in by..by_end {
                let row_start = (py as usize) * stride + (bx as usize) * 4;
                let row_end = (py as usize) * stride + (bx_end as usize) * 4;
                for px in buf.data[row_start..row_end].chunks_exact_mut(4) {
                    px.copy_from_slice(&avg);
                }
            }
            bx = bx_end;
        }
        by = by_end;
    }
}

#[inline]
fn blend_slice_pixel(dst: &mut [u8], rgba: [u8; 4]) {
    let a = u32::from(rgba[3]);
    if a == 0 {
        return;
    }
    if a == 255 {
        dst[0] = rgba[0];
        dst[1] = rgba[1];
        dst[2] = rgba[2];
        dst[3] = 255;
        return;
    }
    let inv = 255 - a;
    dst[0] = ((u32::from(rgba[0]) * a + u32::from(dst[0]) * inv + 127) / 255) as u8;
    dst[1] = ((u32::from(rgba[1]) * a + u32::from(dst[1]) * inv + 127) / 255) as u8;
    dst[2] = ((u32::from(rgba[2]) * a + u32::from(dst[2]) * inv + 127) / 255) as u8;
    dst[3] = 255;
}

fn fill_rect_alpha(buf: &mut RgbaBuffer, x0: i32, y0: i32, x1: i32, y1: i32, rgba: [u8; 4]) {
    let min_x = x0.min(x1).max(0) as usize;
    let max_x = x0.max(x1).min(buf.width as i32).max(0) as usize;
    let min_y = y0.min(y1).max(0) as usize;
    let max_y = y0.max(y1).min(buf.height as i32).max(0) as usize;
    if min_x >= max_x || min_y >= max_y {
        return;
    }
    let stride = (buf.width as usize) * 4;
    for y in min_y..max_y {
        let start = y * stride + min_x * 4;
        let end = y * stride + max_x * 4;
        for px in buf.data[start..end].chunks_exact_mut(4) {
            blend_slice_pixel(px, rgba);
        }
    }
}

/// Anti-aliased round-cap segment renderer that evaluates each pixel in the tight
/// bounding box once (eliminating circle-stamping overdraw).
fn draw_thick_line(
    buf: &mut RgbaBuffer,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    radius: f32,
    rgba: [u8; 4],
) {
    let r = radius.max(1.0);
    let pad = r + 1.5;
    let min_x = (x0.min(x1) - pad).floor().max(0.0) as usize;
    let max_x = (x0.max(x1) + pad).ceil().min(buf.width as f32).max(0.0) as usize;
    let min_y = (y0.min(y1) - pad).floor().max(0.0) as usize;
    let max_y = (y0.max(y1) + pad).ceil().min(buf.height as f32).max(0.0) as usize;
    if min_x >= max_x || min_y >= max_y {
        return;
    }

    let dx = x1 - x0;
    let dy = y1 - y0;
    let len_sq = dx * dx + dy * dy;
    let inv_len_sq = if len_sq > 1e-6 { 1.0 / len_sq } else { 0.0 };
    let stride = (buf.width as usize) * 4;
    let base_alpha = f32::from(rgba[3]);

    for y in min_y..max_y {
        let py = y as f32 + 0.5;
        let row_offset = y * stride;
        for x in min_x..max_x {
            let px = x as f32 + 0.5;
            let t = if len_sq > 1e-6 {
                ((px - x0) * dx + (py - y0) * dy) * inv_len_sq
            } else {
                0.0
            }
            .clamp(0.0, 1.0);
            let cx = x0 + dx * t;
            let cy = y0 + dy * t;
            let dist = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            let cov = (r + 0.5 - dist).clamp(0.0, 1.0);
            if cov > 0.0 {
                let a = (base_alpha * cov).round() as u8;
                let o = row_offset + x * 4;
                blend_slice_pixel(&mut buf.data[o..o + 4], [rgba[0], rgba[1], rgba[2], a]);
            }
        }
    }
}

/// Fast 24-byte PNG header dimension parser (avoids full decode when only dimensions are needed).
pub fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    Some((w, h))
}

/// Reads only the first 24 bytes of a PNG file to extract `(width, height)`.
pub fn png_dimensions_from_file(path: &Path) -> Option<(u32, u32)> {
    let mut file = File::open(path).ok()?;
    let mut header = [0u8; 24];
    file.read_exact(&mut header).ok()?;
    png_dimensions(&header)
}

/// Synthesizes a clean mock desktop dashboard buffer for headless `--snap` demos.
pub fn synthetic_demo_screen(w: u32, h: u32) -> RgbaBuffer {
    let mut data = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let v = y as f32 / h.max(1) as f32;
        for x in 0..w {
            let u = x as f32 / w.max(1) as f32;
            let mut r = 18.0 + 26.0 * (1.0 - v) + 24.0 * u;
            let mut g = 24.0 + 38.0 * (1.0 - v * 0.7);
            let mut b = 42.0 + 52.0 * (0.4 + 0.6 * u);
            if u > 0.14 && u < 0.72 && v > 0.18 && v < 0.76 {
                r = 26.0;
                g = 31.0;
                b = 43.0;
                if v < 0.25 {
                    r = 34.0;
                    g = 41.0;
                    b = 56.0;
                } else if u > 0.18 && u < 0.68 && v > 0.34 && v < 0.66 {
                    let wave = ((u * 26.0).sin() * 0.5 + 0.5) * 0.24 + 0.38;
                    if (v - wave).abs() < 0.012 {
                        r = 52.0;
                        g = 211.0;
                        b = 153.0;
                    }
                }
            }
            let i = ((y * w + x) * 4) as usize;
            data[i] = r.clamp(0.0, 255.0) as u8;
            data[i + 1] = g.clamp(0.0, 255.0) as u8;
            data[i + 2] = b.clamp(0.0, 255.0) as u8;
            data[i + 3] = 255;
        }
    }
    RgbaBuffer { width: w, height: h, data }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnail_scales_and_preserves_color() {
        let mut data = vec![0u8; 400 * 200 * 4];
        for px in data.chunks_exact_mut(4) {
            px.copy_from_slice(&[200, 100, 50, 255]);
        }
        let buf = RgbaBuffer { width: 400, height: 200, data };
        let thumb = buf.thumbnail(160, 112);
        assert_eq!((thumb.width, thumb.height), (160, 80));
        assert_eq!(&thumb.data[0..4], &[200, 100, 50, 255]);
    }

    #[test]
    fn png_encode_and_header_dimensions_match() {
        let buf = synthetic_demo_screen(64, 40);
        let bytes = buf.encode_png().expect("encode png");
        assert_eq!(png_dimensions(&bytes), Some((64, 40)));
    }

    #[test]
    fn privacy_blur_destroys_high_contrast_pattern() {
        let mut data = vec![0u8; 100 * 100 * 4];
        for y in 0..100 {
            for x in 0..100 {
                let c = if (x + y) % 2 == 0 { 255 } else { 0 };
                let i = (y * 100 + x) * 4;
                data[i..i + 4].copy_from_slice(&[c, c, c, 255]);
            }
        }
        let buf = RgbaBuffer { width: 100, height: 100, data };
        let blurred = buf.with_annotations(&[Annotation {
            kind: ToolKind::Blur,
            x0: 0.0,
            y0: 0.0,
            x1: 1.0,
            y1: 1.0,
        }]);
        // Checkerboard pixels in top-left block should collapse to identical dimmed gray.
        assert_eq!(&blurred.data[0..4], &blurred.data[4..8]);
    }

    #[test]
    fn live_blur_preview_applies_committed_and_active_blurs_only() {
        let mut data = vec![0u8; 80 * 80 * 4];
        for y in 0..80 {
            for x in 0..80 {
                let c = if (x + y) % 2 == 0 { 240 } else { 20 };
                let i = (y * 80 + x) * 4;
                data[i..i + 4].copy_from_slice(&[c, c, c, 255]);
            }
        }
        let buf = RgbaBuffer { width: 80, height: 80, data };
        let active = Annotation {
            kind: ToolKind::Blur,
            x0: 0.0,
            y0: 0.0,
            x1: 0.5,
            y1: 0.5,
        };
        let live = buf.with_live_blurs(&[], Some(&active));
        // Inside active blur region: pixels collapsed to uniform dimmed block average.
        assert_eq!(&live.data[0..4], &live.data[4..8]);
        // Outside blur region: original checkerboard untouched.
        let outside_a = (60 * 80 + 60) * 4;
        let outside_b = (60 * 80 + 61) * 4;
        assert_ne!(&live.data[outside_a..outside_a + 4], &live.data[outside_b..outside_b + 4]);
    }
}
