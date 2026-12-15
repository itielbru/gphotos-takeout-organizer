use std::collections::HashMap;

use crate::models::{MatchKind, MatchResult, TakeoutEntry};

const SUPPLEMENTAL_WORD: &str = "supplemental-metadata";

const EDITED_MARKERS: &[&str] = &[
    "-edited",
    "-bearbeitet",
    "-modifié",
    "-ha editado",
    "-editado",
    "-bewerkt",
    "-redigerad",
    "-muokattu",
    "-edytowano",
    "-编辑",
];

const MEDIA_EXTENSIONS: &[&str] = &[
    // Photos
    "jpg", "jpeg", "jfif", "png", "gif", "bmp", "webp", "heic", "heif", "tif", "tiff", "avif",
    // Camera raw
    "dng", "arw", "cr2", "cr3", "crw", "nef", "nrw", "orf", "raf", "rw2", "pef", "srw", "x3f",
    "erf", "kdc", "mef", "mos", "mrw", "sr2", "srf", "dcr", "raw", "3fr",
    // Videos
    "mp4", "mov", "m4v", "avi", "wmv", "mkv", "webm", "3gp", "3g2", "mpg", "mpeg", "m2ts", "mts",
    "ts", "vob", "divx", "flv", "m2t", "mmv", "tod", "dv", "f4v", "lrv",
    // Pixel Motion Photo companion
    "mp",
];

const SIBLINGLESS_VIDEO_EXTENSIONS: &[&str] = &["mp", "mv", "mov", "mp4"];

/// True if `file_name` has a known photo, raw, or video extension.
#[must_use]
pub fn is_media(file_name: &str) -> bool {
    let Some(ext) = extension_lowercase(file_name) else {
        return false;
    };
    MEDIA_EXTENSIONS.contains(&ext.as_str())
}

/// True if `file_name` ends with `.json` (case-insensitive).
#[must_use]
pub fn is_sidecar(file_name: &str) -> bool {
    file_name
        .rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("json"))
}

/// Recovers the media filename from a Takeout JSON sidecar filename by removing
/// trailing `.json` and any (possibly truncated) `.supplemental-metadata` token.
#[must_use]
pub fn recover_media_name_from_sidecar(sidecar_file_name: &str) -> String {
    if !is_sidecar(sidecar_file_name) {
        return sidecar_file_name.to_string();
    }
    let without_json = &sidecar_file_name[..sidecar_file_name.len() - 5];
    strip_supplemental_token(without_json).to_string()
}

fn strip_supplemental_token(name: &str) -> &str {
    let Some((prefix, token)) = name.rsplit_once('.') else {
        return name;
    };
    if is_prefix_of_supplemental(token) {
        prefix
    } else {
        name
    }
}

fn is_prefix_of_supplemental(token: &str) -> bool {
    if token.is_empty() || token.len() > SUPPLEMENTAL_WORD.len() {
        return false;
    }
    let lower = token.to_ascii_lowercase();
    lower.starts_with('s') && SUPPLEMENTAL_WORD.starts_with(&lower)
}

/// Normalizes a media filename to a lowercase matching key without extension,
/// `-edited` markers, or `(N)` duplicate counters.
#[must_use]
pub fn normalize_to_key(media_file_name: &str) -> String {
    let mut name = strip_known_media_extension(media_file_name).to_string();
    loop {
        let before = name.clone();
        name = remove_edited_marker(&name);
        name = remove_duplicate_counter(&name);
        if name == before {
            break;
        }
    }
    name.trim().to_lowercase()
}

fn strip_known_media_extension(name: &str) -> &str {
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return name;
    };
    if (1..=5).contains(&ext.len()) {
        stem
    } else {
        name
    }
}

fn remove_edited_marker(name: &str) -> String {
    let lower = name.to_lowercase();
    for marker in EDITED_MARKERS {
        if lower.ends_with(marker) {
            let new_len = name.len() - marker.len();
            if name.is_char_boundary(new_len) {
                return name[..new_len].to_string();
            }
        }
    }
    name.to_string()
}

fn remove_duplicate_counter(name: &str) -> String {
    if !name.ends_with(')') {
        return name.to_string();
    }
    let Some(open) = name.rfind('(') else {
        return name.to_string();
    };
    let digits = &name[open + 1..name.len() - 1];
    if (1..=3).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit()) {
        name[..open].to_string()
    } else {
        name.to_string()
    }
}

fn extension_lowercase(file_name: &str) -> Option<String> {
    let (_, ext) = file_name.rsplit_once('.')?;
    if ext.is_empty() {
        None
    } else {
        Some(ext.to_ascii_lowercase())
    }
}

/// Global cross-archive, cross-folder sidecar matcher.
#[must_use]
pub fn match_entries(entries: &[TakeoutEntry]) -> Vec<MatchResult> {
    let mut sidecar_by_key: HashMap<String, TakeoutEntry> = HashMap::new();
    for entry in entries.iter().filter(|e| e.is_sidecar()) {
        let recovered = recover_media_name_from_sidecar(entry.file_name());
        let key = normalize_to_key(&recovered);
        sidecar_by_key.entry(key).or_insert_with(|| entry.clone());
    }

    let mut results = Vec::new();
    for entry in entries.iter().filter(|e| !e.is_sidecar()) {
        let key = normalize_to_key(entry.file_name());
        let sidecar = sidecar_by_key.get(&key).cloned();
        let kind = match &sidecar {
            None => MatchKind::Unmatched,
            Some(sc) => classify_match(entry, sc),
        };
        results.push(MatchResult {
            media: entry.clone(),
            sidecar,
            kind,
        });
    }
    results
}

fn classify_match(media: &TakeoutEntry, sidecar: &TakeoutEntry) -> MatchKind {
    let recovered = recover_media_name_from_sidecar(sidecar.file_name());
    if recovered.eq_ignore_ascii_case(media.file_name()) {
        return MatchKind::Exact;
    }

    let media_ext = extension_lowercase(media.file_name());
    let sidecar_ext = extension_lowercase(&recovered);
    if let Some(m_ext) = media_ext.as_deref() {
        if SIBLINGLESS_VIDEO_EXTENSIONS.contains(&m_ext) && sidecar_ext.as_deref() != Some(m_ext) {
            return MatchKind::SiblingInherited;
        }
    }

    if sidecar
        .file_name()
        .to_ascii_lowercase()
        .contains(".supplemental-metadata.")
    {
        MatchKind::TruncatedSupplemental
    } else {
        MatchKind::NormalizedVariant
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovers_truncated_and_legacy_sidecars() {
        assert_eq!(
            recover_media_name_from_sidecar("IMG_1234.jpg.supplemental-metadata.json"),
            "IMG_1234.jpg"
        );
        assert_eq!(
            recover_media_name_from_sidecar("IMG_1234.jpg.supplem.json"),
            "IMG_1234.jpg"
        );
        assert_eq!(
            recover_media_name_from_sidecar("IMG_1234.jpg.json"),
            "IMG_1234.jpg"
        );
    }

    #[test]
    fn normalizes_edited_and_duplicate_variants() {
        assert_eq!(normalize_to_key("IMG_5-edited(1).jpg"), "img_5");
        assert_eq!(normalize_to_key("IMG_5(1)-edited.jpg"), "img_5");
        assert_eq!(normalize_to_key("MVIMG_8.MP"), "mvimg_8");
    }
}
