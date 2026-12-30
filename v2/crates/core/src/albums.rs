use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::paths::relative_forward_slash;

pub const ALBUMS_MANIFEST_FILE: &str = "albums.json";

/// Links a canonical photo into an album directory: symlink -> hardlink -> copy fallback.
pub fn link_album_entry(canonical: &Path, album_entry: &Path) -> io::Result<()> {
    if album_entry.exists() {
        return Ok(());
    }
    if let Some(parent) = album_entry.parent() {
        fs::create_dir_all(parent)?;
    }

    if create_file_symlink(canonical, album_entry).is_ok() {
        return Ok(());
    }
    if fs::hard_link(canonical, album_entry).is_ok() {
        return Ok(());
    }
    copy_keeping_time(canonical, album_entry)
}

/// Places a physical copy of `canonical` into an album directory (`AlbumStrategy::Duplicate`).
pub fn copy_album_entry(canonical: &Path, album_entry: &Path) -> io::Result<()> {
    if album_entry.exists() {
        return Ok(());
    }
    if let Some(parent) = album_entry.parent() {
        fs::create_dir_all(parent)?;
    }
    copy_keeping_time(canonical, album_entry)
}

/// `fs::copy` keeps the modified time on Windows but not elsewhere.
fn copy_keeping_time(from: &Path, to: &Path) -> io::Result<()> {
    fs::copy(from, to)?;
    if let Ok(modified) = fs::metadata(from).and_then(|m| m.modified()) {
        if let Ok(file) = fs::File::options().write(true).open(to) {
            let _ = file.set_modified(modified);
        }
    }
    Ok(())
}

#[cfg(windows)]
fn create_file_symlink(original: &Path, link: &Path) -> io::Result<()> {
    std::os::windows::fs::symlink_file(original, link)
}

#[cfg(unix)]
fn create_file_symlink(original: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(original, link)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AlbumManifestFile {
    file_name: String,
    path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AlbumManifestEntry {
    name: String,
    files: Vec<AlbumManifestFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AlbumManifest {
    schema_version: u32,
    generated_at_utc: String,
    albums: Vec<AlbumManifestEntry>,
}

/// Thread-safe collector for `albums.json` (`AlbumStrategy::JsonManifest`).
#[derive(Default)]
pub struct AlbumManifestCollector {
    entries: Mutex<Vec<(String, String, PathBuf)>>,
}

impl AlbumManifestCollector {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&self, album_name: &str, file_name: &str, canonical_path: &Path) {
        if let Ok(mut guard) = self.entries.lock() {
            guard.push((
                album_name.to_string(),
                file_name.to_string(),
                canonical_path.to_path_buf(),
            ));
        }
    }

    #[must_use]
    pub fn has_entries(&self) -> bool {
        self.entries.lock().map(|g| !g.is_empty()).unwrap_or(false)
    }

    /// Writes `output_root/albums.json` (schema v1), merging with any existing manifest.
    pub fn write(&self, output_root: &Path) -> io::Result<()> {
        let manifest_path = output_root.join(ALBUMS_MANIFEST_FILE);

        // Case-insensitive album key -> (display name, sorted relative path -> fileName).
        let mut merged: BTreeMap<String, (String, BTreeMap<String, String>)> = BTreeMap::new();

        if let Ok(existing_text) = fs::read_to_string(&manifest_path) {
            if let Ok(existing) = serde_json::from_str::<AlbumManifest>(&existing_text) {
                for album in existing.albums {
                    let key = album.name.to_lowercase();
                    let entry = merged
                        .entry(key)
                        .or_insert_with(|| (album.name, BTreeMap::new()));
                    for f in album.files {
                        entry.1.insert(f.path, f.file_name);
                    }
                }
            }
        }

        if let Ok(guard) = self.entries.lock() {
            for (album_name, file_name, canonical) in guard.iter() {
                let key = album_name.to_lowercase();
                let entry = merged
                    .entry(key)
                    .or_insert_with(|| (album_name.clone(), BTreeMap::new()));
                let rel = relative_forward_slash(output_root, canonical);
                entry.1.insert(rel, file_name.clone());
            }
        }

        let albums = merged
            .into_values()
            .map(|(name, files)| AlbumManifestEntry {
                name,
                files: files
                    .into_iter()
                    .map(|(path, file_name)| AlbumManifestFile { file_name, path })
                    .collect(),
            })
            .collect();

        let manifest = AlbumManifest {
            schema_version: 1,
            generated_at_utc: Utc::now().to_rfc3339(),
            albums,
        };

        if let Some(parent) = manifest_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&manifest).map_err(io::Error::other)?;
        fs::write(&manifest_path, json)?;
        Ok(())
    }
}
