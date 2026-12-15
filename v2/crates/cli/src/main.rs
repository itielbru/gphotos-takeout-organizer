use clap::{Parser, ValueEnum};
use gphotos_core::{AlbumStrategy, DuplicateHandling, OutputStructure, ProcessingOptions};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliStructure {
    Yearmonth,
    Albums,
    Flat,
}

impl From<CliStructure> for OutputStructure {
    fn from(value: CliStructure) -> Self {
        match value {
            CliStructure::Yearmonth => Self::YearMonth,
            CliStructure::Albums => Self::Albums,
            CliStructure::Flat => Self::Flat,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliAlbumStrategy {
    Shortcut,
    Duplicate,
    Json,
    Nothing,
}

impl From<CliAlbumStrategy> for AlbumStrategy {
    fn from(value: CliAlbumStrategy) -> Self {
        match value {
            CliAlbumStrategy::Shortcut => Self::Shortcut,
            CliAlbumStrategy::Duplicate => Self::Duplicate,
            CliAlbumStrategy::Json => Self::JsonManifest,
            CliAlbumStrategy::Nothing => Self::Nothing,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliDuplicateHandling {
    Keepbest,
    Keepall,
}

impl From<CliDuplicateHandling> for DuplicateHandling {
    fn from(value: CliDuplicateHandling) -> Self {
        match value {
            CliDuplicateHandling::Keepbest => Self::KeepBest,
            CliDuplicateHandling::Keepall => Self::KeepAll,
        }
    }
}

#[derive(Debug, Parser)]
#[command(
    name = "gptakeout",
    version,
    about = "Organize Google Photos Takeout ZIPs into a clean, dated library (v2 scaffold)."
)]
struct Cli {
    /// Input Takeout ZIP files.
    #[arg(short = 'i', long = "input")]
    inputs: Vec<String>,

    /// Output directory.
    #[arg(short = 'o', long = "output", default_value = "")]
    output: String,

    /// Output folder structure.
    #[arg(long, value_enum, default_value_t = CliStructure::Yearmonth)]
    structure: CliStructure,

    /// Album handling strategy.
    #[arg(long, value_enum, default_value_t = CliAlbumStrategy::Shortcut)]
    albums: CliAlbumStrategy,

    /// Duplicate handling strategy.
    #[arg(long, value_enum, default_value_t = CliDuplicateHandling::Keepbest)]
    duplicates: CliDuplicateHandling,

    /// Fallback IANA timezone when GPS is absent.
    #[arg(long)]
    timezone: Option<String>,

    /// Skip writing EXIF/XMP metadata.
    #[arg(long)]
    no_metadata: bool,

    /// Do not read embedded EXIF dates as fallback.
    #[arg(long)]
    no_exif_fallback: bool,

    /// Plan only without writing output files.
    #[arg(long)]
    dry_run: bool,
}

impl Cli {
    fn into_options(self) -> ProcessingOptions {
        ProcessingOptions {
            input_zips: self.inputs,
            output_directory: self.output,
            output_structure: self.structure.into(),
            album_strategy: self.albums.into(),
            duplicate_handling: self.duplicates.into(),
            fallback_time_zone: self.timezone,
            write_metadata: !self.no_metadata,
            use_exif_fallback: !self.no_exif_fallback,
            dry_run: self.dry_run,
        }
    }
}

fn main() {
    let options = Cli::parse().into_options();
    println!(
        "gptakeout v{} scaffold (inputs={}, dry_run={})",
        gphotos_core::crate_version(),
        options.input_zips.len(),
        options.dry_run
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_albums_json_alias_and_flags() {
        let cli = Cli::try_parse_from([
            "gptakeout",
            "-i",
            "takeout-001.zip",
            "-o",
            "out",
            "--albums",
            "json",
            "--structure",
            "flat",
            "--duplicates",
            "keepall",
            "--dry-run",
        ])
        .expect("CLI args should parse");

        let opts = cli.into_options();
        assert_eq!(opts.input_zips, vec!["takeout-001.zip"]);
        assert_eq!(opts.output_directory, "out");
        assert_eq!(opts.album_strategy, AlbumStrategy::JsonManifest);
        assert_eq!(opts.output_structure, OutputStructure::Flat);
        assert_eq!(opts.duplicate_handling, DuplicateHandling::KeepAll);
        assert!(opts.dry_run);
    }
}
