use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::{DateTime, NaiveDate, Utc};
use sha2::{Digest, Sha256};
use thiserror::Error;
use zip::ZipArchive;

use crate::models::TakeoutEntry;

#[derive(Debug, Error)]
pub enum ArchiveError {
    #[error("failed to open archive '{path}': {source}")]
    Open {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("corrupt ZIP archive '{path}': {source}")]
    Corrupt {
        path: PathBuf,
        #[source]
        source: zip::result::ZipError,
    },
    #[error("entry not found in archive index: {0}")]
    EntryNotFound(String),
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
}

/// Result of streaming one archive entry to disk.
#[derive(Debug, Clone)]
pub struct ExtractResult {
    pub bytes_written: u64,
    pub content_hash: String,
}

/// Opens one or more Takeout ZIP files, indexes all entries globally, and supports
/// thread-safe on-demand streaming extraction with simultaneous SHA-256 hashing.
pub struct TakeoutArchiveReader {
    archives: Vec<Mutex<ZipArchive<File>>>,
}

impl TakeoutArchiveReader {
    /// Opens all ZIP archives in order and returns the reader plus the merged entry index.
    pub fn open_and_index<P: AsRef<Path>>(
        zip_paths: &[P],
    ) -> Result<(Self, Vec<TakeoutEntry>), ArchiveError> {
        let mut normalized_paths: Vec<PathBuf> = Vec::new();
        let mut seen_paths: HashSet<String> = HashSet::new();
        for raw in zip_paths {
            let full =
                fs::canonicalize(raw.as_ref()).unwrap_or_else(|_| raw.as_ref().to_path_buf());
            let key = if cfg!(windows) {
                full.to_string_lossy().to_lowercase()
            } else {
                full.to_string_lossy().into_owned()
            };
            if seen_paths.insert(key) {
                normalized_paths.push(full);
            }
        }

        let mut name_counts: HashMap<String, usize> = HashMap::new();
        for p in &normalized_paths {
            let base = base_name_key(p);
            *name_counts.entry(base).or_insert(0) += 1;
        }

        let mut archives = Vec::with_capacity(normalized_paths.len());
        let mut entries = Vec::new();

        for (archive_index, zip_path) in normalized_paths.iter().enumerate() {
            let file_name = zip_path
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| zip_path.to_string_lossy().into_owned());
            let count = name_counts
                .get(&base_name_key(zip_path))
                .copied()
                .unwrap_or(0);
            let archive_id = if count > 1 {
                zip_path.to_string_lossy().into_owned()
            } else {
                file_name
            };

            let file = File::open(zip_path).map_err(|source| ArchiveError::Open {
                path: zip_path.clone(),
                source,
            })?;
            let mut archive = ZipArchive::new(file).map_err(|source| ArchiveError::Corrupt {
                path: zip_path.clone(),
                source,
            })?;

            let mut seen_in_archive: HashMap<String, usize> = HashMap::new();
            for zip_entry_index in 0..archive.len() {
                let entry = archive.by_index(zip_entry_index)?;
                if entry.is_dir() || entry.name().ends_with('/') {
                    continue;
                }
                let raw_name = entry.name().to_string();
                let leaf = raw_name.rsplit(['/', '\\']).next().unwrap_or("");
                if leaf.is_empty() {
                    continue;
                }

                let last_write_utc = entry.last_modified().and_then(dos_to_utc);
                let occurrence = *seen_in_archive
                    .entry(raw_name.clone())
                    .and_modify(|c| *c += 1)
                    .or_insert(0);

                entries.push(TakeoutEntry {
                    path: raw_name,
                    archive_id: archive_id.clone(),
                    archive_index,
                    zip_entry_index,
                    length: entry.size(),
                    last_write_utc,
                    occurrence,
                });
            }

            archives.push(Mutex::new(archive));
        }

        Ok((Self { archives }, entries))
    }

    /// Reads a small entry (e.g. JSON sidecar) completely into memory.
    pub fn read_all_bytes(&self, entry: &TakeoutEntry) -> Result<Vec<u8>, ArchiveError> {
        let mutex = self
            .archives
            .get(entry.archive_index)
            .ok_or_else(|| ArchiveError::EntryNotFound(entry.path.clone()))?;
        let mut archive = mutex
            .lock()
            .map_err(|_| io::Error::other("archive lock poisoned"))?;
        let mut zip_entry = archive.by_index(entry.zip_entry_index)?;
        let mut buf = Vec::with_capacity(usize::try_from(entry.length).unwrap_or(0));
        zip_entry.read_to_end(&mut buf)?;
        Ok(buf)
    }

    /// Streams one archive entry to `destination`, computing its uppercase SHA-256 hex digest.
    pub fn extract_to(
        &self,
        entry: &TakeoutEntry,
        destination: &Path,
    ) -> Result<ExtractResult, ArchiveError> {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }

        let mutex = self
            .archives
            .get(entry.archive_index)
            .ok_or_else(|| ArchiveError::EntryNotFound(entry.path.clone()))?;
        let mut archive = mutex
            .lock()
            .map_err(|_| io::Error::other("archive lock poisoned"))?;
        let mut zip_entry = archive.by_index(entry.zip_entry_index)?;
        let mut out = File::create(destination)?;

        let mut hasher = Sha256::new();
        let mut buf = [0_u8; 64 * 1024];
        let mut total = 0_u64;
        loop {
            let n = zip_entry.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            out.write_all(&buf[..n])?;
            total += n as u64;
        }
        out.flush()?;

        let digest = hasher.finalize();
        Ok(ExtractResult {
            bytes_written: total,
            content_hash: hex_upper(&digest),
        })
    }
}

fn base_name_key(p: &Path) -> String {
    let base = p
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if cfg!(windows) {
        base.to_lowercase()
    } else {
        base
    }
}

fn dos_to_utc(dt: zip::DateTime) -> Option<DateTime<Utc>> {
    // 1980-01-01 is the DOS epoch sentinel for "no timestamp".
    if dt.year() <= 1980 {
        return None;
    }
    let date = NaiveDate::from_ymd_opt(
        i32::from(dt.year()),
        u32::from(dt.month()),
        u32::from(dt.day()),
    )?;
    let naive = date.and_hms_opt(
        u32::from(dt.hour()),
        u32::from(dt.minute()),
        u32::from(dt.second()),
    )?;
    Some(DateTime::<Utc>::from_naive_utc_and_offset(naive, Utc))
}

/// Formats bytes as an uppercase hexadecimal string.
#[must_use]
pub fn hex_upper(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}
