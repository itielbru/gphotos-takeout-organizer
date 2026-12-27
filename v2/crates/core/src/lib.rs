pub mod albums;
pub mod archive;
pub mod dates;
pub mod exif_reader;
pub mod exiftool;
pub mod journal;
pub mod matching;
pub mod models;
pub mod paths;
pub mod pipeline;
pub mod report;
pub mod runlog;
mod zip_index;

pub use exiftool::{locate_exiftool, ExifMetadata, ExifToolError, ExifToolPool};

pub use models::{
    default_fallback_time_zone, AlbumStrategy, DuplicateHandling, FileOutcome, MatchKind,
    MatchResult, OutputStructure, ProcessingOptions, ProcessingReport, TakeoutEntry, TakeoutGeo,
    TakeoutJson, TakeoutTimestamp,
};
pub use paths::{expand_input_paths, ExpandedInputs};
pub use pipeline::{
    validate_auxiliary_path, validate_options, PipelineError, ProcessingPipeline,
    ProcessingProgress,
};
pub use report::{write_report_csv, write_report_json};
pub use runlog::default_log_path;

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
        assert!(opts.cpu_parallelism >= 1);
        assert!(!crate_version().is_empty());
    }
}
