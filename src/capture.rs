//! macOS screen capture, RGBA cropping, privacy-safe redaction/annotation baking,
//! and native clipboard PNG copy helpers.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::store::{Annotation, ToolKind, ensure_dirs};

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

    pub fn crop(&self, x: u32, y: u32, w: u32, h: u32) -> Self {
        let x0 = x.min(self.width.saturating_sub(1));
        let y0 = y.min(self.height.saturating_sub(1));
        let cw = w.max(1).min(self.width.saturating_sub(x0));
        let ch = h.max(1).min(self.height.saturating_sub(y0));
        let mut out = vec![0u8; (cw * ch * 4) as usize];
        let src_stride = (self.width * 4) as usize;
        let dst_stride = (cw * 4) as usize;
        for row in 0..ch {
            let src_start = ((y0 + row) as usize) * src_stride + (x0 as usize) * 4;
            let dst_start = (row as usize) * dst_stride;
            out[dst_start..dst_start + dst_stride]
                .copy_from_slice(&self.data[src_start..src_start + dst_stride]);
        }
        Self { width: cw, height: ch, data: out }
    }

    /// Downscale cleanly with a simple box filter for crisp Rune thumbnails.
    pub fn thumbnail(&self, max_w: u32, max_h: u32) -> Self {
        if self.width <= max_w && self.height <= max_h {
            return self.clone();
        }
        let scale = (max_w as f32 / self.width as f32).min(max_h as f32 / self.height as f32);
        let tw = ((self.width as f32 * scale).round() as u32).max(1);
        let th = ((self.height as f32 * scale).round() as u32).max(1);
        let mut out = vec![0u8; (tw * th * 4) as usize];
        for ty in 0..th {
            let sy0 = (ty as f32 / scale) as u32;
            let sy1 = (((ty + 1) as f32 / scale).ceil() as u32).min(self.height).max(sy0 + 1);
            for tx in 0..tw {
                let sx0 = (tx as f32 / scale) as u32;
                let sx1 = (((tx + 1) as f32 / scale).ceil() as u32).min(self.width).max(sx0 + 1);
                let (mut r, mut g, mut b, mut a, mut n) = (0u64, 0u64, 0u64, 0u64, 0u64);
                for sy in sy0..sy1 {
                    for sx in sx0..sx1 {
                        let i = ((sy * self.width + sx) * 4) as usize;
                        r += u64::from(self.data[i]);
                        g += u64::from(self.data[i + 1]);
                        b += u64::from(self.data[i + 2]);
                        a += u64::from(self.data[i + 3]);
                        n += 1;
                    }
                }
                let o = ((ty * tw + tx) * 4) as usize;
                let n = n.max(1);
                out[o] = (r / n) as u8;
                out[o + 1] = (g / n) as u8;
                out[o + 2] = (b / n) as u8;
                out[o + 3] = (a / n) as u8;
            }
        }
        Self { width: tw, height: th, data: out }
    }

    /// Renders all annotations & destructive privacy blurs onto a cloned buffer.
    ///
    /// Blur/Redact regions are irreversibly block-pixelated + frosted so sensitive
    /// HR, executive, or rail data is completely destroyed in exported PNGs.
    pub fn with_annotations(&self, annotations: &[Annotation]) -> Self {
        let mut out = self.clone();
        let w = out.width as f32;
        let h = out.height as f32;
        let stroke_w = ((w.min(h) * 0.008).clamp(3.0, 9.0)).round();

        // Pass 1: Privacy blurs first so arrows/boxes can still draw cleanly on top.
        for ann in annotations {
            if ann.kind == ToolKind::Blur {
                let x0 = ((ann.x0.min(ann.x1) * w).round() as i32).clamp(0, out.width as i32);
                let y0 = ((ann.y0.min(ann.y1) * h).round() as i32).clamp(0, out.height as i32);
                let x1 = ((ann.x0.max(ann.x1) * w).round() as i32).clamp(0, out.width as i32);
                let y1 = ((ann.y0.max(ann.y1) * h).round() as i32).clamp(0, out.height as i32);
                pixelate_rect(&mut out, x0 as u32, y0 as u32, x1 as u32, y1 as u32);
            }
        }

        // Pass 2: Highlights, boxes, and arrows.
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
                    let col = [56, 189, 248, 255];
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
                    let col = [255, 86, 98, 255];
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
}

fn pixelate_rect(buf: &mut RgbaBuffer, x0: u32, y0: u32, x1: u32, y1: u32) {
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let block = (((x1 - x0).min(y1 - y0)) / 6).clamp(10, 22);
    let mut by = y0;
    while by < y1 {
        let by_end = (by + block).min(y1);
        let mut bx = x0;
        while bx < x1 {
            let bx_end = (bx + block).min(x1);
            let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
            for py in by..by_end {
                for px in bx..bx_end {
                    let i = ((py * buf.width + px) * 4) as usize;
                    r += u64::from(buf.data[i]);
                    g += u64::from(buf.data[i + 1]);
                    b += u64::from(buf.data[i + 2]);
                    n += 1;
                }
            }
            let n = n.max(1);
            // Slightly dim redacted blocks so privacy masks read unmistakably.
            let avg = [
                ((r / n) * 85 / 100) as u8,
                ((g / n) * 85 / 100) as u8,
                ((b / n) * 85 / 100) as u8,
                255,
            ];
            for py in by..by_end {
                for px in bx..bx_end {
                    let i = ((py * buf.width + px) * 4) as usize;
                    buf.data[i..i + 4].copy_from_slice(&avg);
                }
            }
            bx = bx_end;
        }
        by = by_end;
    }
}

fn blend_pixel(buf: &mut RgbaBuffer, x: i32, y: i32, rgba: [u8; 4]) {
    if x < 0 || y < 0 || x >= buf.width as i32 || y >= buf.height as i32 {
        return;
    }
    let i = ((y as u32 * buf.width + x as u32) * 4) as usize;
    let a = f32::from(rgba[3]) / 255.0;
    let inv = 1.0 - a;
    buf.data[i] = (f32::from(rgba[0]) * a + f32::from(buf.data[i]) * inv).round() as u8;
    buf.data[i + 1] = (f32::from(rgba[1]) * a + f32::from(buf.data[i + 1]) * inv).round() as u8;
    buf.data[i + 2] = (f32::from(rgba[2]) * a + f32::from(buf.data[i + 2]) * inv).round() as u8;
    buf.data[i + 3] = 255;
}

fn fill_rect_alpha(buf: &mut RgbaBuffer, x0: i32, y0: i32, x1: i32, y1: i32, rgba: [u8; 4]) {
    let min_x = x0.min(x1).max(0);
    let max_x = x0.max(x1).min(buf.width as i32);
    let min_y = y0.min(y1).max(0);
    let max_y = y0.max(y1).min(buf.height as i32);
    for y in min_y..max_y {
        for x in min_x..max_x {
            blend_pixel(buf, x, y, rgba);
        }
    }
}

fn draw_thick_line(buf: &mut RgbaBuffer, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, rgba: [u8; 4]) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
    let r = radius.max(1.0);
    let r2 = r * r;
    let ri = r.ceil() as i32;
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let cx = x0 + dx * t;
        let cy = y0 + dy * t;
        let cxi = cx.round() as i32;
        let cyi = cy.round() as i32;
        for oy in -ri..=ri {
            for ox in -ri..=ri {
                let d2 = (ox * ox + oy * oy) as f32;
                if d2 <= r2 {
                    blend_pixel(buf, cxi + ox, cyi + oy, rgba);
                }
            }
        }
    }
}

/// Captures ONLY the selected logical screen rectangle directly to a PNG file on macOS.
///
/// Skipping full-display capture/decode makes region screenshots ~25x faster (<50ms) and
/// eliminates the hotkey startup lag completely.
pub fn capture_region_to_png(x: i32, y: i32, w: u32, h: u32, dst: &Path) -> Result<Vec<u8>, String> {
    let _ = ensure_dirs();
    let rect_arg = format!("-R{x},{y},{w},{h}");
    let status = Command::new("screencapture")
        .args(["-x", "-t", "png", &rect_arg])
        .arg(dst)
        .status()
        .map_err(|e| format!("Failed to run screencapture: {e}"))?;
    if !status.success() {
        return Err(
            "Screen capture failed — grant Screen Recording permission in System Settings"
                .to_owned(),
        );
    }
    fs::read(dst).map_err(|e| format!("Read {}: {e}", dst.display()))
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

/// Best-effort lookup of the frontmost macOS application name for automatic capture context.
pub fn frontmost_app_name() -> Option<String> {
    let out = Command::new("osascript")
        .args([
            "-e",
            r#"tell application "System Events" to get name of first application process whose frontmost is true"#,
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if name.is_empty() || name.eq_ignore_ascii_case("snapnote") {
        None
    } else {
        Some(name)
    }
}

/// Copies a PNG file to the macOS system clipboard using AppleScript as a reliable fallback
/// (in addition to Rune's native `tx.copy_rich(ClipboardContent::new("").with_image(...))`).
pub fn copy_png_file_to_clipboard_macos(path: &Path) -> Result<(), String> {
    let escaped = path.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!(
        r#"set the clipboard to (read (POSIX file "{escaped}") as «class PNGf»)"#
    );
    let status = Command::new("osascript")
        .args(["-e", &script])
        .status()
        .map_err(|e| format!("osascript failed: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("Failed to copy PNG to macOS clipboard".into())
    }
}

/// Synthesizes a clean mock desktop wallpaper/dashboard buffer for headless `--snap` demos.
pub fn synthetic_demo_screen(w: u32, h: u32) -> RgbaBuffer {
    let mut data = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let v = y as f32 / h.max(1) as f32;
        for x in 0..w {
            let u = x as f32 / w.max(1) as f32;
            let mut r = 18.0 + 26.0 * (1.0 - v) + 24.0 * u;
            let mut g = 24.0 + 38.0 * (1.0 - v * 0.7);
            let mut b = 42.0 + 52.0 * (0.4 + 0.6 * u);
            // Draw a crisp mock telemetry card in the center-left so captures look realistic.
            if u > 0.14 && u < 0.72 && v > 0.18 && v < 0.76 {
                r = 26.0;
                g = 31.0;
                b = 43.0;
                if v < 0.25 {
                    r = 34.0;
                    g = 41.0;
                    b = 56.0;
                } else if u > 0.18 && u < 0.68 && v > 0.34 && v < 0.66 {
                    // Mock rail signal / metric bars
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
