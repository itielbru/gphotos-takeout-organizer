use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;

use crate::models::{OutputStructure, TakeoutEntry};

pub const ALL_PHOTOS: &str = "ALL_PHOTOS";

/// Special Google Photos buckets segregated from normal year/month output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecialFolder {
    None,
    Archive,
    Trash,
    LockedFolder,
    PartnerShared,
}

impl SpecialFolder {
    #[must_use]
    pub fn folder_name(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Archive => Some("Archive"),
            Self::Trash => Some("Trash"),
            Self::LockedFolder => Some("LockedFolder"),
            Self::PartnerShared => Some("PartnerShared"),
        }
    }
}

/// Classifies a Takeout source folder into a special bucket.
#[must_use]
pub fn classify_special_folder(folder: &str) -> SpecialFolder {
    let name = last_segment(folder);
    // Takeout names these folders in the account's language (English and Hebrew here).
    if name.eq_ignore_ascii_case("Archive") || name == "ארכיון" {
        return SpecialFolder::Archive;
    }
    if name.eq_ignore_ascii_case("Trash") || name.eq_ignore_ascii_case("Bin") || name == "אשפה"
    {
        return SpecialFolder::Trash;
    }
    if name.to_ascii_lowercase().contains("locked") {
        return SpecialFolder::LockedFolder;
    }
    SpecialFolder::None
}

/// True for `"Photos from YYYY"`-style folders (main library, not an album).
#[must_use]
pub fn is_main_library_folder(folder: &str) -> bool {
    let name = last_segment(folder);
    // `get` rather than slicing: byte 12 can fall inside a non-ASCII letter.
    let english = name
        .get(..12)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("Photos from "));
    let hebrew = name
        .strip_prefix("תמונות משנת ")
        .is_some_and(|year| year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit()));
    english || hebrew
}

/// Returns the final path segment of a folder path.
#[must_use]
pub fn last_segment(folder: &str) -> &str {
    let trimmed = folder.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        return "";
    }
    match trimmed.rfind(['/', '\\']) {
        Some(idx) => &trimmed[idx + 1..],
        None => trimmed,
    }
}

/// Turns a Takeout album folder into a directory name safe on Windows and POSIX.
#[must_use]
pub fn sanitize_album(folder: &str) -> String {
    let name = last_segment(folder);
    let mut sanitized = String::with_capacity(name.len());
    for ch in name.chars() {
        if is_invalid_filename_char(ch) {
            sanitized.push('_');
        } else {
            sanitized.push(ch);
        }
    }
    let trimmed = sanitized.trim_end_matches(['.', ' ']);
    if trimmed.trim().is_empty() {
        ALL_PHOTOS.to_string()
    } else {
        trimmed.to_string()
    }
}

fn is_invalid_filename_char(ch: char) -> bool {
    matches!(
        ch,
        '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '\0'..='\x1f'
    )
}

/// Computes the destination path under `output_root` for a media entry.
#[must_use]
pub fn build_destination_path(
    output_root: &Path,
    structure: OutputStructure,
    media: &TakeoutEntry,
    capture_local: Option<NaiveDateTime>,
) -> PathBuf {
    let folder = media.folder();
    let file_name = media.file_name();
    let special = classify_special_folder(&folder);
    if let Some(bucket) = special.folder_name() {
        return output_root.join(bucket).join(file_name);
    }

    match structure {
        OutputStructure::Flat => output_root.join(ALL_PHOTOS).join(file_name),
        OutputStructure::Albums => output_root.join(sanitize_album(&folder)).join(file_name),
        OutputStructure::YearMonth => build_year_month(output_root, file_name, capture_local),
    }
}

fn build_year_month(
    output_root: &Path,
    file_name: &str,
    capture_local: Option<NaiveDateTime>,
) -> PathBuf {
    let Some(dt) = capture_local else {
        return output_root.join(ALL_PHOTOS).join("Undated").join(file_name);
    };
    let year = dt.format("%Y").to_string();
    let month = dt.format("%Y-%m").to_string();
    output_root
        .join(ALL_PHOTOS)
        .join(year)
        .join(month)
        .join(file_name)
}

/// Moves `temp_path` to `dest` or appends `" (1)"`, `" (2)"`, ... if the target exists.
pub fn move_unique(temp_path: &Path, dest: &Path) -> io::Result<PathBuf> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }

    let final_dest = make_unique(dest)?;
    if let Err(err) = fs::rename(temp_path, &final_dest) {
        // Cross-device fallback (rare when temp is in same tree).
        if err.kind() == io::ErrorKind::CrossesDevices {
            fs::copy(temp_path, &final_dest)?;
            fs::remove_file(temp_path)?;
        } else {
            return Err(err);
        }
    }
    Ok(final_dest)
}

fn make_unique(dest: &Path) -> io::Result<PathBuf> {
    if !dest.exists() {
        return Ok(dest.to_path_buf());
    }

    let parent = dest.parent().unwrap_or_else(|| Path::new(""));
    let stem = dest
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = dest
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();

    for i in 1..=100_000_u32 {
        let candidate = parent.join(format!("{stem} ({i}){ext}"));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }

    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!("Could not find a free name near '{}'", dest.display()),
    ))
}

/// Expands user-supplied file and directory paths into deduplicated `.zip` paths
/// plus any rejected inputs (non-ZIP files or folders containing zero ZIPs).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExpandedInputs {
    pub zips: Vec<PathBuf>,
    pub rejected: Vec<PathBuf>,
}

#[must_use]
pub fn expand_input_paths<P: AsRef<Path>>(inputs: &[P]) -> ExpandedInputs {
    let mut zips = Vec::new();
    let mut rejected = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for raw in inputs {
        let path = raw.as_ref();
        if path.is_dir() {
            let mut found = Vec::new();
            collect_zips_recursive(path, &mut found);
            found.sort_by(|a, b| {
                a.to_string_lossy()
                    .to_lowercase()
                    .cmp(&b.to_string_lossy().to_lowercase())
            });
            if found.is_empty() {
                rejected.push(path.to_path_buf());
            } else {
                for z in found {
                    let key = z.to_string_lossy().to_lowercase();
                    if seen.insert(key) {
                        zips.push(z);
                    }
                }
            }
        } else if is_zip_path(path) {
            let key = path.to_string_lossy().to_lowercase();
            if seen.insert(key) {
                zips.push(path.to_path_buf());
            }
        } else {
            rejected.push(path.to_path_buf());
        }
    }

    ExpandedInputs { zips, rejected }
}

fn collect_zips_recursive(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let path = entry.path();
        if ft.is_dir() {
            collect_zips_recursive(&path, out);
        } else if ft.is_file() && is_zip_path(&path) {
            out.push(path);
        }
    }
}

fn is_zip_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
}

/// Converts a path relative to `root` into a forward-slash string.
#[must_use]
pub fn relative_forward_slash(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_trailing_dots_and_traversal() {
        assert_eq!(
            sanitize_album("Takeout/Google Photos/Trip 2023."),
            "Trip 2023"
        );
        assert_eq!(sanitize_album("../.."), ALL_PHOTOS);
    }

    #[test]
    fn classifies_special_folders() {
        assert_eq!(
            classify_special_folder("Takeout/Google Photos/Archive"),
            SpecialFolder::Archive
        );
        assert_eq!(
            classify_special_folder("Takeout/Google Photos/Bin"),
            SpecialFolder::Trash
        );
        assert_eq!(
            classify_special_folder("Takeout/Google Photos/Locked Folder"),
            SpecialFolder::LockedFolder
        );
    }

    #[test]
    fn non_ascii_album_names_are_not_library_folders_and_do_not_panic() {
        // Byte 12 falls inside a Hebrew letter in this name.
        assert!(!is_main_library_folder("Takeout/Google Photos/אלבום חדש"));
    }

    #[test]
    fn recognizes_hebrew_takeout_folders() {
        assert!(is_main_library_folder(
            "Takeout/Google Photos/תמונות משנת 2023"
        ));
        assert!(!is_main_library_folder(
            "Takeout/Google Photos/תמונות משנת הלימודים"
        ));
        assert_eq!(
            classify_special_folder("Takeout/Google Photos/אשפה"),
            SpecialFolder::Trash
        );
        assert_eq!(
            classify_special_folder("Takeout/Google Photos/ארכיון"),
            SpecialFolder::Archive
        );
    }
}
