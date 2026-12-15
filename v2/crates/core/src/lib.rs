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
    pub write_metadata: bool,
    pub use_exif_fallback: bool,
    pub dry_run: bool,
}

impl Default for ProcessingOptions {
    fn default() -> Self {
        Self {
            input_zips: Vec::new(),
            output_directory: String::new(),
            output_structure: OutputStructure::YearMonth,
            album_strategy: AlbumStrategy::Shortcut,
            duplicate_handling: DuplicateHandling::KeepBest,
            fallback_time_zone: None,
            write_metadata: true,
            use_exif_fallback: true,
            dry_run: false,
        }
    }
}

/// Returns the crate version string.
#[must_use]
pub fn crate_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_options_match_expected_defaults() {
        let opts = ProcessingOptions::default();
        assert_eq!(opts.output_structure, OutputStructure::YearMonth);
        assert_eq!(opts.album_strategy, AlbumStrategy::Shortcut);
        assert_eq!(opts.duplicate_handling, DuplicateHandling::KeepBest);
        assert!(opts.write_metadata);
        assert!(opts.use_exif_fallback);
        assert!(!opts.dry_run);
        assert!(!crate_version().is_empty());
    }
}
