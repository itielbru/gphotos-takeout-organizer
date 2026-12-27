use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Folder layout for organized media output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum OutputStructure {
    #[default]
    YearMonth,
    Albums,
    Flat,
}

/// Strategy for materializing album membership under `YearMonth` or `Flat` structures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum AlbumStrategy {
    #[default]
    Shortcut,
    Duplicate,
    JsonManifest,
    Nothing,
}

/// Strategy for handling duplicate media content across archives and albums.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum DuplicateHandling {
    #[default]
    KeepBest,
    KeepAll,
}

/// Core configuration for a processing run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessingOptions {
    pub input_zips: Vec<String>,
    pub output_directory: String,
    pub output_structure: OutputStructure,
    pub album_strategy: AlbumStrategy,
    pub duplicate_handling: DuplicateHandling,
    pub fallback_time_zone: Option<String>,
    pub exiftool_path: Option<String>,
    pub write_metadata: bool,
    pub use_exif_fallback: bool,
    pub dry_run: bool,
    pub cpu_parallelism: usize,
    pub exiftool_parallelism: usize,
    pub exiftool_timeout_secs: u64,
    /// Where to write the run log; `None` writes no log.
    #[serde(default)]
    pub log_path: Option<String>,
}

impl Default for ProcessingOptions {
    fn default() -> Self {
        Self {
            input_zips: Vec::new(),
            output_directory: String::new(),
            output_structure: OutputStructure::YearMonth,
            album_strategy: AlbumStrategy::Shortcut,
            duplicate_handling: DuplicateHandling::KeepBest,
            fallback_time_zone: default_fallback_time_zone(),
            exiftool_path: None,
            write_metadata: true,
            use_exif_fallback: true,
            dry_run: false,
            cpu_parallelism: std::thread::available_parallelism()
                .map(std::num::NonZeroUsize::get)
                .unwrap_or(4),
            exiftool_parallelism: 2,
            exiftool_timeout_secs: 300,
            log_path: None,
        }
    }
}

/// Resolves the host OS IANA timezone name (or `None` if unavailable).
#[must_use]
pub fn default_fallback_time_zone() -> Option<String> {
    iana_time_zone::get_timezone().ok()
}

/// A single logical file discovered while indexing Takeout ZIP archives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeoutEntry {
    pub path: String,
    pub archive_id: String,
    pub archive_index: usize,
    pub zip_entry_index: usize,
    pub length: u64,
    pub last_write_utc: Option<DateTime<Utc>>,
    pub occurrence: usize,
}

impl TakeoutEntry {
    /// Leaf filename portion of the archive-relative path.
    #[must_use]
    pub fn file_name(&self) -> &str {
        self.path
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(self.path.as_str())
    }

    /// Folder portion normalized to forward slashes (empty if no slash).
    #[must_use]
    pub fn folder(&self) -> String {
        let normalized = self.path.replace('\\', "/");
        match normalized.rfind('/') {
            Some(idx) => normalized[..idx].to_string(),
            None => String::new(),
        }
    }

    /// Resume-journal entry key (matches v1 format for ordinary entries).
    #[must_use]
    pub fn entry_key(&self) -> String {
        if self.occurrence == 0 {
            format!("{}|{}", self.archive_id, self.path)
        } else {
            format!("|{}|{}|{}", self.occurrence, self.archive_id, self.path)
        }
    }

    #[must_use]
    pub fn is_sidecar(&self) -> bool {
        crate::matching::is_sidecar(self.file_name())
    }
}

/// How a media entry was paired with a JSON sidecar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchKind {
    Exact,
    TruncatedSupplemental,
    NormalizedVariant,
    SiblingInherited,
    Unmatched,
}

/// A media entry paired with its optional sidecar.
#[derive(Debug, Clone)]
pub struct MatchResult {
    pub media: TakeoutEntry,
    pub sidecar: Option<TakeoutEntry>,
    pub kind: MatchKind,
}

impl MatchResult {
    #[must_use]
    pub fn is_matched(&self) -> bool {
        self.sidecar.is_some()
    }
}

/// Subset of Google Photos JSON sidecar metadata used by the pipeline.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakeoutJson {
    pub title: Option<String>,
    pub description: Option<String>,
    pub photo_taken_time: Option<TakeoutTimestamp>,
    pub creation_time: Option<TakeoutTimestamp>,
    pub geo_data: Option<TakeoutGeo>,
    pub geo_data_exif: Option<TakeoutGeo>,
    #[serde(default)]
    pub favorited: bool,
}

impl TakeoutJson {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        serde_json::from_str(raw).ok()
    }

    /// Effective UTC capture instant, preferring `photoTakenTime` over `creationTime`.
    #[must_use]
    pub fn captured_utc(&self) -> Option<DateTime<Utc>> {
        self.photo_taken_time
            .as_ref()
            .and_then(TakeoutTimestamp::to_utc)
            .or_else(|| {
                self.creation_time
                    .as_ref()
                    .and_then(TakeoutTimestamp::to_utc)
            })
    }

    /// Best non-zero GPS location, preferring `geoData` over `geoDataExif`.
    #[must_use]
    pub fn best_geo(&self) -> Option<&TakeoutGeo> {
        self.geo_data
            .as_ref()
            .filter(|g| g.is_present())
            .or_else(|| self.geo_data_exif.as_ref().filter(|g| g.is_present()))
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TakeoutTimestamp {
    #[serde(default, deserialize_with = "deserialize_opt_string_or_i64")]
    pub timestamp: Option<i64>,
    pub formatted: Option<String>,
}

impl TakeoutTimestamp {
    #[must_use]
    pub fn to_utc(&self) -> Option<DateTime<Utc>> {
        let secs = self.timestamp?;
        DateTime::<Utc>::from_timestamp(secs, 0)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TakeoutGeo {
    #[serde(default, deserialize_with = "deserialize_f64_or_string")]
    pub latitude: f64,
    #[serde(default, deserialize_with = "deserialize_f64_or_string")]
    pub longitude: f64,
    #[serde(default, deserialize_with = "deserialize_f64_or_string")]
    pub altitude: f64,
}

impl TakeoutGeo {
    #[must_use]
    pub fn is_present(&self) -> bool {
        self.latitude != 0.0 || self.longitude != 0.0
    }
}

fn deserialize_opt_string_or_i64<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match val {
        Some(serde_json::Value::Number(n)) => n.as_i64(),
        Some(serde_json::Value::String(s)) => s.trim().parse::<i64>().ok(),
        _ => None,
    })
}

fn deserialize_f64_or_string<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match val {
        Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(serde_json::Value::String(s)) => s.trim().parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    })
}

/// Outcome recorded for one media file during a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileOutcome {
    pub file_name: String,
    pub source_folder: String,
    pub matched: bool,
    pub date_source: Option<String>,
    pub destination_path: Option<String>,
    pub metadata_written: bool,
    pub is_duplicate: bool,
    pub planned: bool,
    pub error: Option<String>,
}

/// Final summary for a completed run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessingReport {
    pub total_media: usize,
    pub skipped_non_media: usize,
    /// Files a previous run into the same destination already finished.
    pub already_done: usize,
    pub matched: usize,
    pub unmatched: usize,
    pub duplicates: usize,
    pub metadata_written: usize,
    pub special_folder_items: usize,
    pub errors: usize,
    pub cancelled: bool,
    pub dry_run: bool,
    pub error_messages: Vec<String>,
    pub outcomes: Vec<FileOutcome>,
}
