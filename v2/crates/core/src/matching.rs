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
    "erf", "kdc", "mef", "mos", "mrw", "sr2", "srf", "dcr", "raw", "3fr", // Videos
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
        name = split_duplicate_counter(&name).0.to_string();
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

fn split_duplicate_counter(name: &str) -> (&str, Option<u32>) {
    let Some((head, digits)) = name
        .strip_suffix(')')
        .and_then(|rest| rest.rsplit_once('('))
    else {
        return (name, None);
    };
    if (1..=3).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit()) {
        (head, digits.parse().ok())
    } else {
        (name, None)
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

/// What a media filename refers to, once `-edited` and `(N)` are taken apart.
struct MediaName {
    /// Lowercase name with extension: `img_1.jpg`.
    full: String,
    /// Lowercase name without extension: `img_1`.
    stem: String,
    /// Google's `(N)` duplicate counter, 0 when absent.
    counter: u32,
    edited: bool,
}

impl MediaName {
    fn parse(file_name: &str) -> Self {
        let mut name = strip_known_media_extension(file_name).to_string();
        let extension = file_name[name.len()..].to_lowercase();
        let mut counter = 0;
        let mut edited = false;
        loop {
            let unmarked = remove_edited_marker(&name);
            if unmarked != name {
                edited = true;
                name = unmarked;
                continue;
            }
            let (uncounted, n) = split_duplicate_counter(&name);
            if n.is_none() {
                break;
            }
            counter = n.unwrap_or(0);
            name = uncounted.to_string();
        }
        let stem = name.trim().to_lowercase();
        Self {
            full: format!("{stem}{extension}"),
            stem,
            counter,
            edited,
        }
    }

    /// Takeout puts the counter at the end of the sidecar name, so the sidecar of
    /// `A(1).jpg` is `A.jpg.supplemental-metadata(1).json` (or `A.jpg(1).json`).
    fn parse_sidecar(sidecar_file_name: &str) -> Self {
        let without_json = &sidecar_file_name[..sidecar_file_name.len() - 5];
        let (uncounted, counter) = split_duplicate_counter(without_json);
        let mut name = Self::parse(strip_supplemental_token(uncounted));
        if let Some(n) = counter {
            name.counter = n;
        }
        name
    }
}

type NameKey = (String, u32);

/// Lookup tables over one set of entries.
struct SidecarIndex<'a> {
    by_full_name: HashMap<NameKey, Vec<&'a TakeoutEntry>>,
    by_stem: HashMap<NameKey, Vec<&'a TakeoutEntry>>,
    /// Sizes of the media with a given folder, full name and counter.
    media_lengths: HashMap<(String, String, u32), Vec<u64>>,
}

impl<'a> SidecarIndex<'a> {
    fn new(entries: &'a [TakeoutEntry]) -> Self {
        let mut index = Self {
            by_full_name: HashMap::new(),
            by_stem: HashMap::new(),
            media_lengths: HashMap::new(),
        };
        for entry in entries {
            if entry.is_sidecar() {
                let name = MediaName::parse_sidecar(entry.file_name());
                let full = (name.full, name.counter);
                index.by_full_name.entry(full).or_default().push(entry);
                let stem = (name.stem, name.counter);
                index.by_stem.entry(stem).or_default().push(entry);
            } else {
                let name = MediaName::parse(entry.file_name());
                index
                    .media_lengths
                    .entry((entry.folder(), name.full, name.counter))
                    .or_default()
                    .push(entry.length);
            }
        }
        index
    }

    /// A sidecar in the media's own folder always wins. Another folder's sidecar
    /// is borrowed only when it is clear which photo it describes: a wrong date
    /// is worse than none.
    fn find(&self, media: &TakeoutEntry) -> Option<&'a TakeoutEntry> {
        let name = MediaName::parse(media.file_name());
        let folder = media.folder();

        // An edited copy may carry its own counter, e.g. `IMG-edited(1).jpg`.
        let mut counters = vec![name.counter];
        if name.edited && name.counter != 0 {
            counters.push(0);
        }

        for counter in counters {
            let full = self.by_full_name.get(&(name.full.clone(), counter));
            let stem = self.by_stem.get(&(name.stem.clone(), counter));

            for candidates in [full, stem].into_iter().flatten() {
                let local = |same_archive: bool| {
                    candidates.iter().copied().find(|c| {
                        (!same_archive || c.archive_index == media.archive_index)
                            && c.folder() == folder
                    })
                };
                if let Some(found) = local(true).or_else(|| local(false)) {
                    return Some(found);
                }
            }

            for candidates in [full, stem].into_iter().flatten() {
                if let Some(found) = self.borrow(media, &name.full, counter, candidates) {
                    return Some(found);
                }
            }
        }
        None
    }

    fn borrow(
        &self,
        media: &TakeoutEntry,
        full_name: &str,
        counter: u32,
        candidates: &[&'a TakeoutEntry],
    ) -> Option<&'a TakeoutEntry> {
        let mut unverified: Vec<&'a TakeoutEntry> = Vec::new();
        for candidate in candidates.iter().copied() {
            let key = (candidate.folder(), full_name.to_string(), counter);
            match self.media_lengths.get(&key) {
                // The same name and size next to the sidecar: the same photo.
                Some(lengths) if lengths.contains(&media.length) => return Some(candidate),
                // A different photo lives next to this sidecar.
                Some(_) => {}
                None => unverified.push(candidate),
            }
        }
        let first = unverified.first().copied()?;
        let folder = first.folder();
        unverified
            .iter()
            .all(|c| c.folder() == folder)
            .then_some(first)
    }
}

/// Sidecar matcher across all archives and folders.
#[must_use]
pub fn match_entries(entries: &[TakeoutEntry]) -> Vec<MatchResult> {
    let index = SidecarIndex::new(entries);

    let mut results = Vec::new();
    for entry in entries.iter().filter(|e| !e.is_sidecar()) {
        let sidecar = index.find(entry).cloned();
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

    fn entry(path: &str, length: u64) -> TakeoutEntry {
        TakeoutEntry {
            path: path.to_string(),
            archive_id: "takeout-001.zip".to_string(),
            archive_index: 0,
            zip_entry_index: 0,
            length,
            last_write_utc: None,
            occurrence: 0,
        }
    }

    fn sidecar_of(entries: &[TakeoutEntry], media: &str) -> Option<String> {
        match_entries(entries)
            .into_iter()
            .find(|r| r.media.path == media)
            .expect("media entry")
            .sidecar
            .map(|s| s.path)
    }

    #[test]
    fn same_name_in_two_folders_keeps_each_own_sidecar() {
        let e = [
            entry("2019/IMG_1.jpg", 10),
            entry("2019/IMG_1.jpg.supplemental-metadata.json", 1),
            entry("2023/IMG_1.jpg", 20),
            entry("2023/IMG_1.jpg.supplemental-metadata.json", 1),
        ];
        assert_eq!(
            sidecar_of(&e, "2023/IMG_1.jpg").as_deref(),
            Some("2023/IMG_1.jpg.supplemental-metadata.json")
        );
    }

    #[test]
    fn numbered_duplicate_uses_numbered_sidecar() {
        for numbered in ["a/A.jpg.supplemental-metadata(1).json", "a/A.jpg(1).json"] {
            let e = [
                entry("a/A.jpg", 10),
                entry("a/A.jpg.supplemental-metadata.json", 1),
                entry("a/A(1).jpg", 20),
                entry("a/A(1).MP4", 30),
                entry(numbered, 1),
            ];
            assert_eq!(sidecar_of(&e, "a/A(1).jpg").as_deref(), Some(numbered));
            assert_eq!(sidecar_of(&e, "a/A(1).MP4").as_deref(), Some(numbered));
            assert_eq!(
                sidecar_of(&e, "a/A.jpg").as_deref(),
                Some("a/A.jpg.supplemental-metadata.json")
            );
        }
    }

    #[test]
    fn numbered_duplicate_without_sidecar_does_not_borrow() {
        let e = [
            entry("a/A.jpg", 10),
            entry("a/A.jpg.supplemental-metadata.json", 1),
            entry("a/A(1).jpg", 20),
        ];
        assert_eq!(sidecar_of(&e, "a/A(1).jpg"), None);
    }

    #[test]
    fn same_stem_different_extension_prefers_own_sidecar() {
        let e = [
            entry("a/B.jpg", 10),
            entry("a/B.jpg.supplemental-metadata.json", 1),
            entry("a/B.png", 20),
            entry("a/B.png.supplemental-metadata.json", 1),
        ];
        assert_eq!(
            sidecar_of(&e, "a/B.png").as_deref(),
            Some("a/B.png.supplemental-metadata.json")
        );
    }

    #[test]
    fn album_copy_borrows_from_the_folder_holding_the_same_photo() {
        let e = [
            entry("2019/IMG_1.jpg", 10),
            entry("2019/IMG_1.jpg.json", 1),
            entry("2023/IMG_1.jpg", 20),
            entry("2023/IMG_1.jpg.json", 1),
            entry("Trip/IMG_1.jpg", 20),
        ];
        assert_eq!(
            sidecar_of(&e, "Trip/IMG_1.jpg").as_deref(),
            Some("2023/IMG_1.jpg.json")
        );
    }

    #[test]
    fn different_photo_in_another_folder_is_not_borrowed() {
        let e = [
            entry("2019/IMG_1.jpg", 10),
            entry("2019/IMG_1.jpg.json", 1),
            entry("Trip/IMG_1.jpg", 20),
        ];
        assert_eq!(sidecar_of(&e, "Trip/IMG_1.jpg"), None);
    }

    #[test]
    fn ambiguous_cross_folder_sidecars_stay_unmatched() {
        let e = [
            entry("2019/IMG_1.jpg.json", 1),
            entry("2023/IMG_1.jpg.json", 1),
            entry("Trip/IMG_1.jpg", 20),
        ];
        assert_eq!(sidecar_of(&e, "Trip/IMG_1.jpg"), None);
    }
}
