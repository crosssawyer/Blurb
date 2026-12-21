//! Local filesystem persistence, atomic JSON saves, retention cleanup, and
//! legacy migration for Blurb (`~/Documents/Blurb/`).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rune_json::{parse_owned, to_string_pretty};

use crate::model::{CaptureItem, StoreData, unix_now};
use crate::platform;

pub fn data_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("BLURB_DIR")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom);
    }
    if let Ok(custom) = std::env::var("SNAPNOTE_DIR")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(home).join("Documents/Blurb")
}

pub fn media_dir() -> PathBuf {
    data_dir().join("Screenshots")
}

pub fn store_path() -> PathBuf {
    data_dir().join("notes.json")
}

pub fn socket_path() -> PathBuf {
    if let Ok(custom) = std::env::var("BLURB_DIR")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom).join("blurb.sock");
    }
    if let Ok(custom) = std::env::var("SNAPNOTE_DIR")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom).join("blurb.sock");
    }
    PathBuf::from("/tmp/blurb-ipc.sock")
}

pub fn ensure_dirs() -> io::Result<()> {
    fs::create_dir_all(media_dir())
}

/// Deletes exported and raw PNG files associated with an item (best-effort).
pub fn delete_item_files(item: &CaptureItem) {
    if let Some(p) = &item.image_path {
        let _ = fs::remove_file(p);
    }
    if let Some(p) = &item.raw_image_path {
        let _ = fs::remove_file(p);
    }
}

/// Prunes expired items from `store` and deletes their PNG files on disk.
pub fn prune_expired_with_files(store: &mut StoreData) -> usize {
    let expired = store.take_expired_at(unix_now());
    let count = expired.len();
    for item in &expired {
        delete_item_files(item);
    }
    count
}

/// Returns `(png_file_count, total_bytes)` currently stored in `~/Documents/Blurb/Screenshots`.
pub fn storage_stats() -> (usize, u64) {
    let Ok(entries) = fs::read_dir(media_dir()) else {
        return (0, 0);
    };
    let mut count = 0usize;
    let mut bytes = 0u64;
    for entry in entries.flatten() {
        if let Ok(meta) = entry.metadata()
            && meta.is_file()
        {
            count += 1;
            bytes = bytes.saturating_add(meta.len());
        }
    }
    (count, bytes)
}

/// Formats a byte size cleanly for Settings (`1.4 MB`, `320 KB`, `0 KB`).
pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{} KB", bytes / 1024)
    } else if bytes == 0 {
        "0 KB".into()
    } else {
        "1 KB".into()
    }
}

/// Opens `~/Documents/Blurb` in the OS file manager (ensuring the folder exists first).
pub fn open_data_dir() {
    let _ = ensure_dirs();
    platform::open_folder(&data_dir());
}

/// One-time migration from legacy `~/.local/share/snapnote/store.json` into `~/Documents/Blurb/`.
fn migrate_legacy_store_if_needed() {
    if std::env::var("BLURB_DIR").is_ok() || std::env::var("SNAPNOTE_DIR").is_ok() {
        return;
    }
    if store_path().exists() {
        return;
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    let legacy_store = PathBuf::from(home).join(".local/share/snapnote/store.json");
    let Ok(raw) = fs::read_to_string(&legacy_store) else {
        return;
    };
    let Ok(val) = parse_owned(&raw) else {
        return;
    };
    let mut data = StoreData::from_json(&val);
    let _ = ensure_dirs();
    let media = media_dir();
    for item in &mut data.items {
        if let Some(old_img) = item.image_path.clone()
            && let Some(name) = Path::new(&old_img).file_name()
        {
            let new_dst = media.join(name);
            if fs::copy(&old_img, &new_dst).is_ok() {
                item.image_path = Some(new_dst.to_string_lossy().into_owned());
            }
        }
        if let Some(old_raw) = item.raw_image_path.clone()
            && let Some(name) = Path::new(&old_raw).file_name()
        {
            let new_dst = media.join(name);
            if fs::copy(&old_raw, &new_dst).is_ok() {
                item.raw_image_path = Some(new_dst.to_string_lossy().into_owned());
            }
        }
    }
    let _ = save_store(&data);
}

pub fn load_store() -> StoreData {
    migrate_legacy_store_if_needed();
    let path = store_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return StoreData::default();
    };
    let mut data = match parse_owned(&raw) {
        Ok(val) => StoreData::from_json(&val),
        Err(_) => StoreData::default(),
    };
    if prune_expired_with_files(&mut data) > 0 {
        let _ = save_store(&data);
    }
    data
}

pub fn save_store(data: &StoreData) -> io::Result<()> {
    ensure_dirs()?;
    let path = store_path();
    let tmp = path.with_extension("json.tmp");
    let json = to_string_pretty(&data.to_json())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    fs::write(&tmp, json.as_bytes())?;
    fs::rename(&tmp, &path)?;
    Ok(())
}

pub fn alloc_media_paths(id: u64) -> (PathBuf, PathBuf) {
    let dir = media_dir();
    let raw = dir.join(format!("snap-{id}-raw.png"));
    let exported = dir.join(format!("snap-{id}.png"));
    (raw, exported)
}

pub fn copy_external_image_into_media(src: &Path, id: u64) -> io::Result<(PathBuf, PathBuf)> {
    ensure_dirs()?;
    let (raw, exported) = alloc_media_paths(id);
    fs::copy(src, &raw)?;
    fs::copy(src, &exported)?;
    Ok((raw, exported))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_byte_sizes_cleanly() {
        assert_eq!(format_bytes(0), "0 KB");
        assert_eq!(format_bytes(512), "1 KB");
        assert_eq!(format_bytes(32 * 1024), "32 KB");
        assert_eq!(format_bytes(1_572_864), "1.5 MB");
    }
}
