use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Mutex;

use clap::{Parser, ValueEnum};
use gphotos_core::{
    default_fallback_time_zone, default_log_path, expand_input_paths, locate_exiftool,
    validate_auxiliary_path, write_report_csv, write_report_json, AlbumStrategy, DuplicateHandling,
    OutputStructure, ProcessingOptions, ProcessingPipeline, ProcessingProgress,
};

// Exit codes matching v1: 0 ok, 1 completed with errors, 2 invalid options, 3 cancelled.
const EXIT_OK: u8 = 0;
const EXIT_ERRORS: u8 = 1;
const EXIT_INVALID: u8 = 2;
const EXIT_CANCELLED: u8 = 3;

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
    about = "Organize Google Photos Takeout ZIPs (or folders of ZIPs) into a clean, dated library."
)]
struct Cli {
    /// Input Takeout ZIP files or folders containing ZIP files (repeatable).
    #[arg(short = 'i', long = "input")]
    inputs: Vec<PathBuf>,

    /// Bare positional input ZIPs or folders (convenience shorthand for -i).
    #[arg(value_name = "INPUT")]
    positional_inputs: Vec<PathBuf>,

    /// Output directory.
    #[arg(short = 'o', long = "output")]
    output: PathBuf,

    /// Output folder structure.
    #[arg(long, value_enum, default_value_t = CliStructure::Yearmonth)]
    structure: CliStructure,

    /// Album handling strategy.
    #[arg(long, value_enum, default_value_t = CliAlbumStrategy::Shortcut)]
    albums: CliAlbumStrategy,

    /// Duplicate handling strategy.
    #[arg(long, value_enum, default_value_t = CliDuplicateHandling::Keepbest)]
    duplicates: CliDuplicateHandling,

    /// Fallback IANA timezone when GPS is absent (defaults to system timezone).
    #[arg(long)]
    timezone: Option<String>,

    /// Skip writing EXIF/XMP metadata.
    #[arg(long)]
    no_metadata: bool,

    /// Do not read embedded EXIF dates as fallback.
    #[arg(long)]
    no_exif_fallback: bool,

    /// Explicit path to exiftool executable (auto-detected otherwise).
    #[arg(long)]
    exiftool: Option<PathBuf>,

    /// CPU-bound worker parallelism.
    #[arg(long)]
    cpu: Option<usize>,

    /// Concurrent ExifTool processes.
    #[arg(long)]
    exif_parallel: Option<usize>,

    /// Plan and report only; write no media files.
    #[arg(long)]
    dry_run: bool,

    /// Write a per-file report (.csv or .json).
    #[arg(long)]
    report: Option<PathBuf>,

    /// Write the run log here (default: the GPhotosTakeout logs folder).
    #[arg(long, conflicts_with = "no_log")]
    log: Option<PathBuf>,

    /// Do not write a log file.
    #[arg(long)]
    no_log: bool,
}

impl Cli {
    fn all_raw_inputs(&self) -> Vec<PathBuf> {
        let mut all = self.inputs.clone();
        all.extend(self.positional_inputs.iter().cloned());
        all
    }

    fn log_path(&self) -> Option<String> {
        if self.no_log {
            return None;
        }
        self.log
            .clone()
            .or_else(default_log_path)
            .map(|p| p.to_string_lossy().into_owned())
    }

    fn build_options(
        &self,
        resolved_zips: Vec<String>,
        exiftool_path: Option<String>,
    ) -> ProcessingOptions {
        let mut opts = ProcessingOptions {
            input_zips: resolved_zips,
            output_directory: self.output.to_string_lossy().into_owned(),
            output_structure: self.structure.into(),
            album_strategy: self.albums.into(),
            duplicate_handling: self.duplicates.into(),
            fallback_time_zone: self.timezone.clone().or_else(default_fallback_time_zone),
            exiftool_path,
            write_metadata: !self.no_metadata,
            use_exif_fallback: !self.no_exif_fallback,
            dry_run: self.dry_run,
            log_path: self.log_path(),
            ..ProcessingOptions::default()
        };
        if let Some(cpu) = self.cpu {
            opts.cpu_parallelism = cpu.max(1);
        }
        if let Some(ep) = self.exif_parallel {
            opts.exiftool_parallelism = ep.max(1);
        }
        opts
    }
}

fn format_eta(seconds: Option<f64>) -> String {
    let Some(secs) = seconds.filter(|s| s.is_finite() && *s >= 0.0) else {
        return "--:--:--".to_string();
    };
    let total = secs.round() as u64;
    let hours = total / 3600;
    let mins = (total % 3600) / 60;
    let rem = total % 60;
    format!("{hours:02}:{mins:02}:{rem:02}")
}

fn run_cli(cli: &Cli) -> u8 {
    let raw_inputs = cli.all_raw_inputs();
    if raw_inputs.is_empty() {
        eprintln!("Error: at least one input ZIP or folder is required (-i <path>).");
        return EXIT_INVALID;
    }

    let expanded = expand_input_paths(&raw_inputs);
    for rejected in &expanded.rejected {
        eprintln!(
            "Warning: skipped '{}' (not a .zip file or folder with no .zip files).",
            rejected.display()
        );
    }
    if expanded.zips.is_empty() {
        eprintln!("Error: no .zip archives found in the provided input(s).");
        return EXIT_INVALID;
    }

    let resolved_zips: Vec<String> = expanded
        .zips
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    let exiftool_path = if cli.no_metadata {
        None
    } else if let Some(ref explicit) = cli.exiftool {
        if explicit.is_file() {
            Some(explicit.to_string_lossy().into_owned())
        } else {
            eprintln!(
                "Warning: ExifTool not found at '{}'; continuing without metadata.",
                explicit.display()
            );
            None
        }
    } else {
        locate_exiftool().map(|p| p.to_string_lossy().into_owned())
    };

    let options = cli.build_options(resolved_zips, exiftool_path);

    if let Some(ref report_path) = cli.report {
        if let Err(err) = validate_auxiliary_path(&options.input_zips, report_path) {
            eprintln!("Error: {err}");
            return EXIT_INVALID;
        }
    }

    // The log is appended to while running, so it cannot also be the report.
    if let (Some(report), Some(log)) = (cli.report.as_ref(), options.log_path.as_ref()) {
        if validate_auxiliary_path(std::slice::from_ref(log), report).is_err() {
            eprintln!("Error: --report and --log must be different files.");
            return EXIT_INVALID;
        }
    }

    println!(
        "gptakeout v{}{}",
        gphotos_core::crate_version(),
        if options.dry_run { "  [DRY RUN]" } else { "" }
    );
    println!(
        "  input(s): {}   output: {}",
        options.input_zips.len(),
        options.output_directory
    );
    match options.exiftool_path.as_deref() {
        Some(path) if options.write_metadata => println!("  metadata: on ({path})"),
        _ => println!("  metadata: off"),
    }
    if let Some(ref log) = options.log_path {
        println!("  log: {log}");
    }
    println!();

    let last_len = Mutex::new(0_usize);
    let on_progress = |p: &ProcessingProgress| {
        let line = if p.phase == "Processing" {
            format!(
                "\r{}: {}/{} ({:.0}%)  {:.1}/s  ETA {}  err {}",
                p.phase,
                p.processed,
                p.total,
                p.fraction() * 100.0,
                p.items_per_second(),
                format_eta(p.eta_seconds()),
                p.errors
            )
        } else {
            format!("\r{}...", p.phase)
        };
        if let Ok(mut prev) = last_len.lock() {
            let pad = prev.saturating_sub(line.len());
            print!("{line}{}", " ".repeat(pad));
            let _ = io::stdout().flush();
            *prev = line.len();
        }
    };

    let report = match ProcessingPipeline::run(&options, None, Some(&on_progress)) {
        Ok(r) => r,
        Err(err) => {
            println!();
            eprintln!("Error: {err}");
            return EXIT_INVALID;
        }
    };

    println!();
    println!();
    println!(
        "{}",
        if options.dry_run {
            "Dry-run plan:"
        } else {
            "Done:"
        }
    );
    println!("  total media       : {}", report.total_media);
    println!("  skipped non-media : {}", report.skipped_non_media);
    println!("  done previously   : {}", report.already_done);
    println!("  matched to JSON   : {}", report.matched);
    println!("  unmatched         : {}", report.unmatched);
    println!("  duplicates        : {}", report.duplicates);
    println!("  metadata written  : {}", report.metadata_written);
    println!("  special folders   : {}", report.special_folder_items);
    println!("  errors            : {}", report.errors);

    if !report.error_messages.is_empty() {
        println!();
        println!("First errors:");
        for msg in report.error_messages.iter().take(10) {
            println!("  - {msg}");
        }
    }

    if let Some(ref report_path) = cli.report {
        let is_csv = report_path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("csv"));
        let res = if is_csv {
            write_report_csv(&report, report_path)
        } else {
            write_report_json(&report, report_path)
        };
        match res {
            Ok(()) => {
                println!();
                println!("Report written to: {}", report_path.display());
            }
            Err(err) => {
                eprintln!("Error writing report: {err}");
                return EXIT_ERRORS;
            }
        }
    }

    if report.cancelled {
        EXIT_CANCELLED
    } else if report.errors > 0 {
        EXIT_ERRORS
    } else {
        EXIT_OK
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    ExitCode::from(run_cli(&cli))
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
            "--cpu",
            "2",
        ])
        .expect("CLI args should parse");

        let opts = cli.build_options(vec!["takeout-001.zip".to_string()], None);
        assert_eq!(opts.input_zips, vec!["takeout-001.zip"]);
        assert_eq!(opts.output_directory, "out");
        assert_eq!(opts.album_strategy, AlbumStrategy::JsonManifest);
        assert_eq!(opts.output_structure, OutputStructure::Flat);
        assert_eq!(opts.duplicate_handling, DuplicateHandling::KeepAll);
        assert_eq!(opts.cpu_parallelism, 2);
        assert!(opts.dry_run);
    }

    #[test]
    fn formats_eta_over_24_hours_without_wrapping() {
        assert_eq!(format_eta(Some(25.0 * 3600.0 + 65.0)), "25:01:05");
        assert_eq!(format_eta(None), "--:--:--");
    }

    #[test]
    fn rejects_report_path_colliding_with_input_zip() {
        let cli = Cli::try_parse_from([
            "gptakeout",
            "-i",
            "takeout-001.zip",
            "-o",
            "out",
            "--report",
            "takeout-001.zip",
            "--no-metadata",
        ])
        .expect("CLI args should parse");

        assert_eq!(run_cli(&cli), EXIT_INVALID);
    }
}
