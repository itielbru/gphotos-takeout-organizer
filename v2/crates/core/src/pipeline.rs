use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use chrono::{DateTime, NaiveDateTime, Utc};
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::albums::{
    copy_album_entry, link_album_entry, AlbumManifestCollector, ALBUMS_MANIFEST_FILE,
};
use crate::archive::{hex_upper, ArchiveError, TakeoutArchiveReader};
use crate::dates::{
    format_offset_seconds, resolve_date, DateSource, ResolvedDate, TimezoneResolver,
};
use crate::exif_reader::try_read_exif_date;
use crate::exiftool::{ExifMetadata, ExifToolPool};
use crate::journal::{ResumeJournal, JOURNAL_FILE_NAME};
use crate::matching::{is_media, match_entries};
use crate::models::{
    AlbumStrategy, DuplicateHandling, FileOutcome, MatchResult, OutputStructure, ProcessingOptions,
    ProcessingReport, TakeoutJson,
};
use crate::paths::{
    build_destination_path, classify_special_folder, is_main_library_folder, last_segment,
    move_unique, sanitize_album, SpecialFolder,
};
use crate::runlog::RunLog;

#[derive(Debug, Error)]
pub enum PipelineError {
    #[error("validation error: {0}")]
    Validation(String),
    #[error(transparent)]
    Archive(#[from] ArchiveError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("internal error while processing this file: {0}")]
    Internal(String),
}

/// Live progress snapshot emitted during processing.
#[derive(Debug, Clone)]
pub struct ProcessingProgress {
    pub phase: &'static str,
    pub total: usize,
    pub processed: usize,
    pub current_file: Option<String>,
    pub errors: usize,
    pub elapsed_seconds: f64,
}

impl ProcessingProgress {
    #[must_use]
    pub fn fraction(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.processed as f64 / self.total as f64
        }
    }

    #[must_use]
    pub fn items_per_second(&self) -> f64 {
        if self.elapsed_seconds > 0.0 {
            self.processed as f64 / self.elapsed_seconds
        } else {
            0.0
        }
    }

    #[must_use]
    pub fn eta_seconds(&self) -> Option<f64> {
        let rate = self.items_per_second();
        if rate > 0.0 && self.total > self.processed {
            Some((self.total - self.processed) as f64 / rate)
        } else {
            None
        }
    }
}

/// Validates processing options before running the pipeline.
pub fn validate_options(options: &ProcessingOptions) -> Result<(), PipelineError> {
    if options.input_zips.is_empty() {
        return Err(PipelineError::Validation(
            "at least one input ZIP file is required".to_string(),
        ));
    }
    if options.output_directory.trim().is_empty() {
        return Err(PipelineError::Validation(
            "output directory is required".to_string(),
        ));
    }
    if let Some(tz) = options
        .fallback_time_zone
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if tz.parse::<chrono_tz::Tz>().is_err() {
            return Err(PipelineError::Validation(format!(
                "invalid IANA timezone: '{tz}'"
            )));
        }
    }
    for zip in &options.input_zips {
        let p = Path::new(zip);
        if !p.exists() {
            return Err(PipelineError::Validation(format!(
                "input ZIP not found: '{zip}'"
            )));
        }
    }
    Ok(())
}

/// Checks that an auxiliary output file (e.g. `--report`) cannot overwrite an input archive.
pub fn validate_auxiliary_path(
    input_zips: &[String],
    auxiliary: &Path,
) -> Result<(), PipelineError> {
    let aux_full = normalize_for_compare(auxiliary);
    for zip in input_zips {
        let zip_full = normalize_for_compare(Path::new(zip));
        if aux_full == zip_full {
            return Err(PipelineError::Validation(format!(
                "output path '{}' conflicts with input archive '{}'",
                auxiliary.display(),
                zip
            )));
        }
    }
    Ok(())
}

fn normalize_for_compare(path: &Path) -> String {
    let resolved = fs::canonicalize(path).unwrap_or_else(|_| {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(path))
                .unwrap_or_else(|_| path.to_path_buf())
        }
    });
    let s = resolved.to_string_lossy().replace('\\', "/");
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s
    }
}

enum DedupState {
    InProgress,
    Published(PathBuf),
    Failed,
}

/// Thread-safe content-hash deduplicator matching v1 owner/waiter semantics.
struct HashDeduplicator {
    state: Mutex<HashMap<String, DedupState>>,
    cv: Condvar,
}

enum Claim<'a> {
    Owner(OwnedHash<'a>),
    Duplicate(Option<PathBuf>),
}

/// The right to publish one content hash. Dropping it without publishing, on an
/// error or a panic, hands the hash to the next copy instead of leaving it waiting.
struct OwnedHash<'a> {
    dedup: &'a HashDeduplicator,
    hash: String,
    published: bool,
}

impl OwnedHash<'_> {
    fn publish(mut self, canonical: PathBuf) {
        self.dedup.publish(&self.hash, canonical);
        self.published = true;
    }
}

impl Drop for OwnedHash<'_> {
    fn drop(&mut self) {
        if !self.published {
            self.dedup.fail(&self.hash);
        }
    }
}

impl HashDeduplicator {
    fn new() -> Self {
        Self {
            state: Mutex::new(HashMap::new()),
            cv: Condvar::new(),
        }
    }

    fn claim_or_wait(&self, hash: &str) -> Claim<'_> {
        let mut guard = self.state.lock().expect("dedup lock poisoned");
        loop {
            match guard.get(hash) {
                None => {
                    guard.insert(hash.to_string(), DedupState::InProgress);
                    return Claim::Owner(self.owned(hash));
                }
                Some(DedupState::Published(path)) => {
                    return Claim::Duplicate(Some(path.clone()));
                }
                Some(DedupState::Failed) => {
                    guard.insert(hash.to_string(), DedupState::InProgress);
                    return Claim::Owner(self.owned(hash));
                }
                Some(DedupState::InProgress) => {
                    guard = self.cv.wait(guard).expect("dedup condvar poisoned");
                }
            }
        }
    }

    fn owned(&self, hash: &str) -> OwnedHash<'_> {
        OwnedHash {
            dedup: self,
            hash: hash.to_string(),
            published: false,
        }
    }

    fn publish(&self, hash: &str, canonical: PathBuf) {
        if let Ok(mut guard) = self.state.lock() {
            guard.insert(hash.to_string(), DedupState::Published(canonical));
            self.cv.notify_all();
        }
    }

    fn fail(&self, hash: &str) {
        if let Ok(mut guard) = self.state.lock() {
            guard.insert(hash.to_string(), DedupState::Failed);
            self.cv.notify_all();
        }
    }
}

struct Counters {
    matched: AtomicUsize,
    unmatched: AtomicUsize,
    duplicates: AtomicUsize,
    metadata_written: AtomicUsize,
    special_items: AtomicUsize,
    errors: AtomicUsize,
    processed: AtomicUsize,
}

impl Counters {
    fn new() -> Self {
        Self {
            matched: AtomicUsize::new(0),
            unmatched: AtomicUsize::new(0),
            duplicates: AtomicUsize::new(0),
            metadata_written: AtomicUsize::new(0),
            special_items: AtomicUsize::new(0),
            errors: AtomicUsize::new(0),
            processed: AtomicUsize::new(0),
        }
    }
}

/// Core end-to-end processing pipeline.
pub struct ProcessingPipeline;

impl ProcessingPipeline {
    /// Runs the full pipeline synchronously (using a scoped Rayon thread pool when `cpu_parallelism > 1`).
    pub fn run(
        options: &ProcessingOptions,
        cancel: Option<&AtomicBool>,
        progress: Option<&(dyn Fn(&ProcessingProgress) + Send + Sync)>,
    ) -> Result<ProcessingReport, PipelineError> {
        let log = open_log(options)?;
        let log = log.as_ref();
        if let Some(log) = log {
            log_start(log, options);
        }
        let result = Self::process(options, cancel, progress, log);
        if let Some(log) = log {
            log_end(log, &result);
        }
        result
    }

    fn process(
        options: &ProcessingOptions,
        cancel: Option<&AtomicBool>,
        progress: Option<&(dyn Fn(&ProcessingProgress) + Send + Sync)>,
        log: Option<&RunLog>,
    ) -> Result<ProcessingReport, PipelineError> {
        validate_options(options)?;

        let clock = Instant::now();
        emit_progress(progress, "Indexing", 0, 0, None, 0, &clock);

        let (reader, entries) = TakeoutArchiveReader::open_and_index(&options.input_zips)?;

        emit_progress(progress, "Matching", entries.len(), 0, None, 0, &clock);
        let matches = match_entries(&entries);
        let total_non_sidecar = matches.len();
        let media: Vec<MatchResult> = matches
            .into_iter()
            .filter(|m| is_media(m.media.file_name()))
            .collect();
        let skipped_non_media = total_non_sidecar - media.len();
        if let Some(log) = log {
            log.info(&format!(
                "indexed entries={} media={} skipped_non_media={skipped_non_media}",
                entries.len(),
                media.len()
            ));
        }

        let output_root = PathBuf::from(&options.output_directory);
        // A preview reads no journal and leaves nothing behind in the destination.
        let journal = if options.dry_run {
            None
        } else {
            Some(ResumeJournal::open(&output_root)?)
        };
        let tz = TimezoneResolver::new(options.fallback_time_zone.as_deref());
        let dedup = HashDeduplicator::new();
        let album_manifest = AlbumManifestCollector::new();
        let counters = Counters::new();
        let outcomes: Mutex<Vec<FileOutcome>> = Mutex::new(Vec::with_capacity(media.len()));
        let error_messages: Mutex<Vec<String>> = Mutex::new(Vec::new());

        let already_done = AtomicUsize::new(0);

        let exif_pool = start_exif_pool_or_none(options, &counters, &error_messages);

        let work = |m: &MatchResult| {
            if is_cancelled(cancel) {
                return;
            }
            let key = m.media.entry_key();
            if journal.as_ref().is_some_and(|j| j.is_done(&key)) {
                already_done.fetch_add(1, Ordering::Relaxed);
                let done = counters.processed.fetch_add(1, Ordering::Relaxed) + 1;
                emit_progress(
                    progress,
                    "Processing",
                    media.len(),
                    done,
                    Some(m.media.file_name().to_string()),
                    counters.errors.load(Ordering::Relaxed),
                    &clock,
                );
                return;
            }

            if m.is_matched() {
                counters.matched.fetch_add(1, Ordering::Relaxed);
            } else {
                counters.unmatched.fetch_add(1, Ordering::Relaxed);
            }

            // A panic on one unusual file must not end the whole run.
            let outcome = match contain_panic(|| {
                process_one(
                    m,
                    options,
                    &output_root,
                    &reader,
                    &tz,
                    &dedup,
                    &album_manifest,
                    exif_pool.as_ref(),
                    &counters,
                )
            }) {
                Ok(out) => {
                    if let Some(ref err) = out.error {
                        counters.errors.fetch_add(1, Ordering::Relaxed);
                        if let Ok(mut msgs) = error_messages.lock() {
                            msgs.push(format!("{}: {err}", m.media.file_name()));
                        }
                    } else if let Some(journal) = journal.as_ref() {
                        let _ = journal.mark_done(&key);
                    }
                    out
                }
                Err(err) => {
                    counters.errors.fetch_add(1, Ordering::Relaxed);
                    let msg = err.to_string();
                    if let Ok(mut msgs) = error_messages.lock() {
                        msgs.push(format!("{}: {msg}", m.media.file_name()));
                    }
                    FileOutcome {
                        file_name: m.media.file_name().to_string(),
                        source_folder: m.media.folder(),
                        matched: m.is_matched(),
                        date_source: None,
                        destination_path: None,
                        metadata_written: false,
                        is_duplicate: false,
                        planned: false,
                        error: Some(msg),
                    }
                }
            };

            if let Some(log) = log {
                log_file(log, m, &outcome);
            }

            if let Ok(mut list) = outcomes.lock() {
                list.push(outcome);
            }

            let done = counters.processed.fetch_add(1, Ordering::Relaxed) + 1;
            emit_progress(
                progress,
                "Processing",
                media.len(),
                done,
                Some(m.media.file_name().to_string()),
                counters.errors.load(Ordering::Relaxed),
                &clock,
            );
        };

        // Takeout lists an archived photo in its year folder too. Archive goes
        // first, and finishes, so the copy that duplicate removal keeps is there.
        let (archived, rest): (Vec<&MatchResult>, Vec<&MatchResult>) = media
            .iter()
            .partition(|m| classify_special_folder(&m.media.folder()) == SpecialFolder::Archive);

        let threads = options.cpu_parallelism.max(1);
        if threads == 1 {
            for m in archived.into_iter().chain(rest) {
                work(m);
            }
        } else {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .map_err(|e| PipelineError::Io(std::io::Error::other(e.to_string())))?;
            pool.install(|| {
                archived.into_par_iter().for_each(work);
                rest.into_par_iter().for_each(work);
            });
        }

        if !options.dry_run
            && options.album_strategy == AlbumStrategy::JsonManifest
            && album_manifest.has_entries()
        {
            if let Err(err) = album_manifest.write(&output_root) {
                counters.errors.fetch_add(1, Ordering::Relaxed);
                if let Ok(mut msgs) = error_messages.lock() {
                    msgs.push(format!("Could not write albums.json: {err}"));
                }
            }
        }

        if let Some(pool) = exif_pool {
            // A file that was written with a warning is not a failed file.
            let diagnostics = pool.drain_errors();
            let (warnings, errors): (Vec<&str>, Vec<&str>) = diagnostics
                .lines()
                .filter(|line| !line.trim().is_empty())
                .partition(|line| line.starts_with("Warning"));
            if let Some(log) = log {
                for warning in warnings {
                    log.info(&format!("exiftool {warning}"));
                }
            }
            let exif_errors = errors.join("\n");
            if !exif_errors.is_empty() {
                counters.errors.fetch_add(1, Ordering::Relaxed);
                if let Ok(mut msgs) = error_messages.lock() {
                    msgs.push(format!("ExifTool reported issues:\n{}", exif_errors.trim()));
                }
            }
        }

        Ok(ProcessingReport {
            total_media: media.len(),
            skipped_non_media,
            already_done: already_done.into_inner(),
            matched: counters.matched.load(Ordering::Relaxed),
            unmatched: counters.unmatched.load(Ordering::Relaxed),
            duplicates: counters.duplicates.load(Ordering::Relaxed),
            metadata_written: counters.metadata_written.load(Ordering::Relaxed),
            special_folder_items: counters.special_items.load(Ordering::Relaxed),
            errors: counters.errors.load(Ordering::Relaxed),
            cancelled: is_cancelled(cancel),
            dry_run: options.dry_run,
            error_messages: error_messages.into_inner().unwrap_or_default(),
            outcomes: outcomes.into_inner().unwrap_or_default(),
        })
    }
}

/// Opens the run log, refusing a path that would append to a file the run relies on.
/// A log that cannot be created is skipped: it must not stop the run.
fn open_log(options: &ProcessingOptions) -> Result<Option<RunLog>, PipelineError> {
    let Some(path) = options.log_path.as_deref().map(Path::new) else {
        return Ok(None);
    };
    validate_auxiliary_path(&options.input_zips, path)?;
    let output = Path::new(&options.output_directory);
    for reserved in [JOURNAL_FILE_NAME, ALBUMS_MANIFEST_FILE] {
        if normalize_for_compare(path) == normalize_for_compare(&output.join(reserved)) {
            return Err(PipelineError::Validation(format!(
                "log path cannot be '{reserved}' in the output folder"
            )));
        }
    }
    Ok(RunLog::open(path).ok())
}

fn log_start(log: &RunLog, options: &ProcessingOptions) {
    log.info(&format!(
        "start version={} os={} arch={}",
        crate::crate_version(),
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    // Debug output of the options keeps new settings in the log without edits here.
    log.info(&format!("options {options:?}"));
}

fn log_file(log: &RunLog, m: &MatchResult, outcome: &FileOutcome) {
    let line = format!(
        "file=\"{}\" match={:?} sidecar=\"{}\" date={} duplicate={} metadata={} -> \"{}\"",
        m.media.path,
        m.kind,
        m.sidecar.as_ref().map_or("", |s| s.path.as_str()),
        outcome.date_source.as_deref().unwrap_or("none"),
        outcome.is_duplicate,
        outcome.metadata_written,
        outcome.destination_path.as_deref().unwrap_or("")
    );
    match &outcome.error {
        Some(err) => log.error(&format!("{line} error={err}")),
        None => log.info(&line),
    }
}

fn log_end(log: &RunLog, result: &Result<ProcessingReport, PipelineError>) {
    match result {
        Ok(report) => {
            for message in &report.error_messages {
                log.error(message);
            }
            log.info(&format!(
                "done total={} matched={} unmatched={} duplicates={} metadata_written={} errors={} cancelled={} already_done={}",
                report.total_media,
                report.matched,
                report.unmatched,
                report.duplicates,
                report.metadata_written,
                report.errors,
                report.cancelled,
                report.already_done
            ));
        }
        Err(err) => log.error(&format!("run failed: {err}")),
    }
}

fn start_exif_pool_or_none(
    options: &ProcessingOptions,
    counters: &Counters,
    error_messages: &Mutex<Vec<String>>,
) -> Option<ExifToolPool> {
    if !options.write_metadata || options.dry_run {
        return None;
    }
    let path = options
        .exiftool_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    let timeout = Duration::from_secs(options.exiftool_timeout_secs.max(1));
    match ExifToolPool::start(path, options.exiftool_parallelism, timeout) {
        Ok(pool) => Some(pool),
        Err(err) => {
            counters.errors.fetch_add(1, Ordering::Relaxed);
            if let Ok(mut msgs) = error_messages.lock() {
                msgs.push(format!(
                    "ExifTool failed to start ({err}). Files were organized and dated without embedded metadata."
                ));
            }
            None
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn process_one(
    m: &MatchResult,
    options: &ProcessingOptions,
    output_root: &Path,
    reader: &TakeoutArchiveReader,
    tz: &TimezoneResolver,
    dedup: &HashDeduplicator,
    album_manifest: &AlbumManifestCollector,
    exif_pool: Option<&ExifToolPool>,
    counters: &Counters,
) -> Result<FileOutcome, PipelineError> {
    let media = &m.media;
    let folder = media.folder();
    let file_name = media.file_name();

    let json = match &m.sidecar {
        Some(sc) => {
            let bytes = reader.read_all_bytes(sc)?;
            let text = String::from_utf8_lossy(&bytes);
            TakeoutJson::parse(&text)
        }
        None => None,
    };

    let mut resolved = resolve_date(file_name, json.as_ref(), None, Some(&folder));
    let (mut local_date, mut utc_date, mut offset) = compute_times(resolved, json.as_ref(), tz);

    let is_special = classify_special_folder(&folder) != SpecialFolder::None;
    if is_special {
        counters.special_items.fetch_add(1, Ordering::Relaxed);
    }

    let mut dest = build_destination_path(output_root, options.output_structure, media, local_date);

    let mut outcome = FileOutcome {
        file_name: file_name.to_string(),
        source_folder: folder.clone(),
        matched: m.is_matched(),
        date_source: resolved.source.as_str().map(str::to_string),
        destination_path: Some(dest.to_string_lossy().into_owned()),
        metadata_written: false,
        is_duplicate: false,
        planned: false,
        error: None,
    };

    if options.dry_run {
        outcome.planned = true;
        return Ok(outcome);
    }

    let is_album_copy = !is_special
        && !is_main_library_folder(&folder)
        && options.output_structure != OutputStructure::Albums;

    let token = stable_token(&media.entry_key());
    let temp_path = append_suffix(&dest, &format!(".{token}.part"));
    let _guard = TempCleanup(&temp_path);

    let extract = reader.extract_to(media, &temp_path)?;

    if options.use_exif_fallback && resolved.source != DateSource::Json {
        if let Some(exif_date) = try_read_exif_date(&temp_path) {
            resolved = resolve_date(file_name, json.as_ref(), Some(exif_date), Some(&folder));
            (local_date, utc_date, offset) = compute_times(resolved, json.as_ref(), tz);
            dest = build_destination_path(output_root, options.output_structure, media, local_date);
            outcome.date_source = resolved.source.as_str().map(str::to_string);
            outcome.destination_path = Some(dest.to_string_lossy().into_owned());
        }
    }

    // A date read from the file itself is already in it. With no sidecar there is
    // nothing to add, and rewriting only risks the file.
    let exif_pool = exif_pool.filter(|_| json.is_some() || resolved.source != DateSource::Exif);

    if options.duplicate_handling == DuplicateHandling::KeepBest {
        match dedup.claim_or_wait(&extract.content_hash) {
            Claim::Duplicate(Some(canonical)) => {
                counters.duplicates.fetch_add(1, Ordering::Relaxed);
                let _ = fs::remove_file(&temp_path);
                if is_album_copy {
                    materialize_album_entry(
                        options,
                        output_root,
                        album_manifest,
                        &folder,
                        file_name,
                        &canonical,
                    )?;
                }
                outcome.is_duplicate = true;
                outcome.destination_path = Some(canonical.to_string_lossy().into_owned());
                return Ok(outcome);
            }
            claim => {
                let final_dest = move_unique(&temp_path, &dest)?;
                // Tag BEFORE publishing the owner path so album copies/hardlinks
                // always receive the tagged bytes (v1.3.3 #32 guarantee).
                tag_file(
                    &mut outcome,
                    &final_dest,
                    json.as_ref(),
                    local_date,
                    utc_date,
                    offset.as_deref(),
                    exif_pool,
                    counters,
                );
                set_capture_time(&final_dest, local_date, utc_date, tz);
                if let Claim::Owner(owned) = claim {
                    owned.publish(final_dest.clone());
                }
                if is_album_copy {
                    materialize_album_entry(
                        options,
                        output_root,
                        album_manifest,
                        &folder,
                        file_name,
                        &final_dest,
                    )?;
                }
                outcome.destination_path = Some(final_dest.to_string_lossy().into_owned());
                return Ok(outcome);
            }
        }
    }

    let final_dest = move_unique(&temp_path, &dest)?;
    tag_file(
        &mut outcome,
        &final_dest,
        json.as_ref(),
        local_date,
        utc_date,
        offset.as_deref(),
        exif_pool,
        counters,
    );
    set_capture_time(&final_dest, local_date, utc_date, tz);
    if is_album_copy {
        materialize_album_entry(
            options,
            output_root,
            album_manifest,
            &folder,
            file_name,
            &final_dest,
        )?;
    }
    outcome.destination_path = Some(final_dest.to_string_lossy().into_owned());
    Ok(outcome)
}

#[allow(clippy::too_many_arguments)]
fn tag_file(
    outcome: &mut FileOutcome,
    final_dest: &Path,
    json: Option<&TakeoutJson>,
    local_date: Option<NaiveDateTime>,
    utc_date: Option<DateTime<Utc>>,
    offset: Option<&str>,
    exif_pool: Option<&ExifToolPool>,
    counters: &Counters,
) {
    let Some(pool) = exif_pool else {
        return;
    };
    let meta = build_metadata(json, local_date, utc_date, offset);
    if meta.is_empty() {
        return;
    }
    match pool.write(final_dest, &meta) {
        Ok(()) => {
            counters.metadata_written.fetch_add(1, Ordering::Relaxed);
            outcome.metadata_written = true;
        }
        Err(err) => {
            outcome.error = Some(err.to_string());
        }
    }
}

/// Sets the modified time to the capture time, after ExifTool has rewritten the
/// file. Best effort: a file system that refuses must not fail the file.
fn set_capture_time(
    path: &Path,
    local_date: Option<NaiveDateTime>,
    utc_date: Option<DateTime<Utc>>,
    tz: &TimezoneResolver,
) {
    let Some(taken) = utc_date.or_else(|| local_date.map(|local| tz.local_to_utc(local))) else {
        return;
    };
    if let Ok(file) = fs::File::options().write(true).open(path) {
        let _ = file.set_modified(taken.into());
    }
}

fn build_metadata(
    json: Option<&TakeoutJson>,
    local_date: Option<NaiveDateTime>,
    utc_date: Option<DateTime<Utc>>,
    offset: Option<&str>,
) -> ExifMetadata {
    let geo = json.and_then(TakeoutJson::best_geo);
    ExifMetadata {
        date_taken_local: local_date,
        date_taken_utc: utc_date,
        offset: offset.map(str::to_string),
        latitude: geo.map(|g| g.latitude),
        longitude: geo.map(|g| g.longitude),
        altitude: geo.filter(|g| g.altitude != 0.0).map(|g| g.altitude),
        description: json
            .and_then(|j| j.description.as_deref())
            .filter(|d| !d.trim().is_empty())
            .map(str::to_string),
        favorited: json.is_some_and(|j| j.favorited),
    }
}

fn compute_times(
    resolved: ResolvedDate,
    json: Option<&TakeoutJson>,
    tz: &TimezoneResolver,
) -> (Option<NaiveDateTime>, Option<DateTime<Utc>>, Option<String>) {
    let Some(dt) = resolved.value else {
        return (None, None, None);
    };
    if !resolved.has_value() {
        return (None, None, None);
    }
    if !resolved.is_utc {
        // Wall-clock time with no known zone: there is no UTC instant to write.
        return (Some(dt), None, None);
    }
    let geo = json.and_then(TakeoutJson::best_geo);
    let (local, offset_secs) = tz.resolve_local_with_offset(dt, geo);
    let utc = DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc);
    let offset = if offset_secs == 0 && geo.is_none() {
        None
    } else {
        Some(format_offset_seconds(offset_secs))
    };
    (Some(local), Some(utc), offset)
}

fn materialize_album_entry(
    options: &ProcessingOptions,
    output_root: &Path,
    album_manifest: &AlbumManifestCollector,
    folder: &str,
    file_name: &str,
    canonical: &Path,
) -> Result<(), PipelineError> {
    let album_path = output_root
        .join("Albums")
        .join(sanitize_album(folder))
        .join(file_name);
    match options.album_strategy {
        AlbumStrategy::Shortcut => link_album_entry(canonical, &album_path)?,
        AlbumStrategy::Duplicate => copy_album_entry(canonical, &album_path)?,
        AlbumStrategy::JsonManifest => {
            album_manifest.record(last_segment(folder), file_name, canonical);
        }
        AlbumStrategy::Nothing => {}
    }
    Ok(())
}

fn contain_panic<T>(work: impl FnOnce() -> Result<T, PipelineError>) -> Result<T, PipelineError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|payload| {
        let reason = payload
            .downcast_ref::<&str>()
            .map(ToString::to_string)
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown cause".to_string());
        Err(PipelineError::Internal(reason))
    })
}

fn stable_token(key: &str) -> String {
    let digest = Sha256::digest(key.as_bytes());
    hex_upper(&digest[..4])
}

fn append_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

fn is_cancelled(cancel: Option<&AtomicBool>) -> bool {
    cancel.is_some_and(|flag| flag.load(Ordering::Relaxed))
}

fn emit_progress(
    progress: Option<&(dyn Fn(&ProcessingProgress) + Send + Sync)>,
    phase: &'static str,
    total: usize,
    processed: usize,
    current_file: Option<String>,
    errors: usize,
    clock: &Instant,
) {
    if let Some(cb) = progress {
        cb(&ProcessingProgress {
            phase,
            total,
            processed,
            current_file,
            errors,
            elapsed_seconds: clock.elapsed().as_secs_f64(),
        });
    }
}

struct TempCleanup<'a>(&'a Path);

impl Drop for TempCleanup<'_> {
    fn drop(&mut self) {
        if self.0.exists() {
            let _ = fs::remove_file(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_in_one_file_becomes_that_files_error() {
        let result: Result<(), PipelineError> = contain_panic(|| panic!("byte index 12"));
        assert!(result.unwrap_err().to_string().contains("byte index 12"));
    }

    #[test]
    fn a_claim_dropped_without_publishing_does_not_block_the_next_copy() {
        let dedup = HashDeduplicator::new();
        let panicked = contain_panic(|| {
            let Claim::Owner(_claim) = dedup.claim_or_wait("hash") else {
                panic!("first claim must own");
            };
            panic!("while owning");
            #[allow(unreachable_code)]
            Ok(())
        });
        assert!(panicked.is_err());
        assert!(matches!(dedup.claim_or_wait("hash"), Claim::Owner(_)));
    }
}
