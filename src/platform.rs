//! OS-specific platform bridge (screen capture, frontmost app, clipboard PNG, file manager).
//!
//! Isolating OS commands here keeps the rest of Blurb cross-platform and makes
//! adding Windows/Linux backends straightforward.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::storage::ensure_dirs;

/// Captures ONLY the selected logical screen rectangle directly to a PNG file.
///
/// Skipping full-display capture/decode makes region screenshots ~25x faster (<50ms) and
/// eliminates hotkey startup lag completely.
#[cfg(target_os = "macos")]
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

#[cfg(not(target_os = "macos"))]
pub fn capture_region_to_png(
    _x: i32,
    _y: i32,
    _w: u32,
    _h: u32,
    _dst: &Path,
) -> Result<Vec<u8>, String> {
    Err("Region capture backend is not yet implemented for this OS".to_owned())
}

/// Best-effort lookup of the frontmost application name for automatic capture context.
#[cfg(target_os = "macos")]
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
    if name.is_empty()
        || name.eq_ignore_ascii_case("snapnote")
        || name.eq_ignore_ascii_case("blurb")
    {
        None
    } else {
        Some(name)
    }
}

#[cfg(not(target_os = "macos"))]
pub fn frontmost_app_name() -> Option<String> {
    None
}

/// Copies a PNG file to the OS clipboard as a native PNG pasteboard fallback
/// (in addition to Rune's `tx.copy_rich(ClipboardContent::new("").with_image(...))`).
#[cfg(target_os = "macos")]
pub fn copy_png_file_to_clipboard(path: &Path) -> Result<(), String> {
    let escaped = path
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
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

#[cfg(not(target_os = "macos"))]
pub fn copy_png_file_to_clipboard(_path: &Path) -> Result<(), String> {
    Ok(())
}

/// Opens a directory in the OS file manager (Finder on macOS, Explorer on Windows, xdg-open on Linux).
pub fn open_folder(path: &Path) {
    #[cfg(target_os = "macos")]
    let _ = Command::new("/usr/bin/open").arg(path).spawn();

    #[cfg(target_os = "windows")]
    let _ = Command::new("explorer").arg(path).spawn();

    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = Command::new("xdg-open").arg(path).spawn();
}

/// Opens macOS System Settings directly to Privacy & Security → Screen Recording.
pub fn open_screen_recording_settings() {
    #[cfg(target_os = "macos")]
    let _ = Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
        .spawn();
}
