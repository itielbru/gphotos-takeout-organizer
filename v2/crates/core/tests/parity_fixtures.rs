use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use gphotos_core::albums::ALBUMS_MANIFEST_FILE;
use gphotos_core::archive::hex_upper;
use gphotos_core::journal::JOURNAL_FILE_NAME;
use gphotos_core::paths::relative_forward_slash;
use gphotos_core::{
    AlbumStrategy, DuplicateHandling, OutputStructure, ProcessingOptions, ProcessingPipeline,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExpectedCase {
    schema_version: u32,
    id: String,
    options: ExpectedOptions,
    report: ExpectedReport,
    expected_files: Vec<ExpectedFile>,
    absent_paths: Vec<String>,
    expected_outcomes: Vec<ExpectedOutcome>,
    albums_json: Option<ExpectedAlbumsJson>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExpectedOptions {
    input_zips: Vec<String>,
    output_structure: OutputStructure,
    album_strategy: AlbumStrategy,
    duplicate_handling: DuplicateHandling,
    fallback_time_zone: Option<String>,
    use_exif_fallback: bool,
    dry_run: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExpectedReport {
    total_media: usize,
    skipped_non_media: usize,
    matched: usize,
    unmatched: usize,
    duplicates: usize,
    metadata_written: usize,
    special_folder_items: usize,
    errors: usize,
    dry_run: bool,
}

#[derive(Debug, Deserialize)]
struct ExpectedFile {
    path: String,
    sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExpectedOutcome {
    file_name: String,
    source_folder: String,
    matched: bool,
    date_source: Option<String>,
    is_duplicate: bool,
    planned: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExpectedAlbumsJson {
    schema_version: u32,
    albums: Vec<ExpectedAlbum>,
}

#[derive(Debug, Deserialize)]
struct ExpectedAlbum {
    name: String,
    files: Vec<ExpectedAlbumFile>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExpectedAlbumFile {
    file_name: String,
    path: String,
}

fn find_parity_cases_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut cur = manifest_dir.as_path();
    loop {
        let candidate = cur.join("tests").join("parity").join("cases");
        if candidate.is_dir() {
            return candidate;
        }
        cur = cur
            .parent()
            .expect("could not locate tests/parity/cases from CARGO_MANIFEST_DIR");
    }
}

fn hash_file(path: &Path) -> String {
    let bytes = fs::read(path).expect("failed to read file for hashing");
    hex_upper(&Sha256::digest(&bytes))
}

fn collect_files(cur: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(cur).expect("read_dir failed").flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// `expected.v2.json` holds the cases where v2 deliberately differs from v1.
fn expected_path(case_dir: &Path) -> PathBuf {
    let v2 = case_dir.join("expected.v2.json");
    if v2.is_file() {
        v2
    } else {
        case_dir.join("expected.json")
    }
}

#[test]
fn all_shared_golden_parity_cases_pass() {
    let cases_root = find_parity_cases_root();
    let mut case_dirs: Vec<PathBuf> = fs::read_dir(&cases_root)
        .expect("read parity cases dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    case_dirs.sort();

    assert_eq!(case_dirs.len(), 13, "expected all 13 golden parity cases");

    let sandbox = std::env::temp_dir().join(format!("gphotos-v2-parity-{}", std::process::id()));
    let _ = fs::remove_dir_all(&sandbox);
    fs::create_dir_all(&sandbox).expect("create temp sandbox");

    for case_dir in &case_dirs {
        let case_id = case_dir.file_name().unwrap().to_string_lossy().into_owned();
        let expected_raw =
            fs::read_to_string(expected_path(&case_dir)).expect("read expected.json");
        let expected: ExpectedCase =
            serde_json::from_str(&expected_raw).expect("parse expected.json");
        assert_eq!(expected.schema_version, 1, "case {case_id}");
        assert_eq!(expected.id, case_id, "case {case_id}");

        let input_dir = case_dir.join("input");
        let input_zips: Vec<String> = expected
            .options
            .input_zips
            .iter()
            .map(|name| input_dir.join(name).to_string_lossy().into_owned())
            .collect();

        // Snapshot input archive hashes to assert read-only input protection.
        let hashes_before: Vec<(String, String)> = input_zips
            .iter()
            .map(|p| (p.clone(), hash_file(Path::new(p))))
            .collect();

        let case_sandbox = sandbox.join(&case_id);
        let output_dir = case_sandbox.join("nested").join("out");
        fs::create_dir_all(&output_dir).expect("create nested output dir");

        let opts = ProcessingOptions {
            input_zips,
            output_directory: output_dir.to_string_lossy().into_owned(),
            output_structure: expected.options.output_structure,
            album_strategy: expected.options.album_strategy,
            duplicate_handling: expected.options.duplicate_handling,
            fallback_time_zone: expected.options.fallback_time_zone.clone(),
            write_metadata: false,
            use_exif_fallback: expected.options.use_exif_fallback,
            dry_run: expected.options.dry_run,
            cpu_parallelism: 1,
            ..ProcessingOptions::default()
        };

        let report = ProcessingPipeline::run(&opts, None, None)
            .unwrap_or_else(|e| panic!("case '{case_id}' failed: {e}"));

        // 1. Input archives untouched.
        for (zip_path, before) in &hashes_before {
            assert_eq!(
                hash_file(Path::new(zip_path)),
                *before,
                "case '{case_id}' mutated input '{zip_path}'"
            );
        }

        // 2. No file escaped above output_dir.
        let mut all_sandbox_files = Vec::new();
        collect_files(&case_sandbox, &mut all_sandbox_files);
        for f in &all_sandbox_files {
            assert!(
                f.starts_with(&output_dir),
                "case '{case_id}' escaped output dir: {}",
                f.display()
            );
        }

        // 3. Report counts.
        assert_eq!(
            report.total_media, expected.report.total_media,
            "case {case_id} total_media"
        );
        assert_eq!(
            report.skipped_non_media, expected.report.skipped_non_media,
            "case {case_id} skipped_non_media"
        );
        assert_eq!(
            report.matched, expected.report.matched,
            "case {case_id} matched"
        );
        assert_eq!(
            report.unmatched, expected.report.unmatched,
            "case {case_id} unmatched"
        );
        assert_eq!(
            report.duplicates, expected.report.duplicates,
            "case {case_id} duplicates"
        );
        assert_eq!(
            report.metadata_written, expected.report.metadata_written,
            "case {case_id} metadata_written"
        );
        assert_eq!(
            report.special_folder_items, expected.report.special_folder_items,
            "case {case_id} special_folder_items"
        );
        assert_eq!(
            report.errors, expected.report.errors,
            "case {case_id} errors"
        );
        assert_eq!(
            report.dry_run, expected.report.dry_run,
            "case {case_id} dry_run"
        );

        // 4. Exact output file set & SHA-256 digests.
        let validate_albums = expected.albums_json.is_some();
        let mut out_files = Vec::new();
        collect_files(&output_dir, &mut out_files);
        let mut actual_map: BTreeMap<String, String> = BTreeMap::new();
        for f in out_files {
            let rel = relative_forward_slash(&output_dir, &f);
            if rel == JOURNAL_FILE_NAME {
                continue;
            }
            if validate_albums && rel == ALBUMS_MANIFEST_FILE {
                continue;
            }
            actual_map.insert(rel, hash_file(&f));
        }

        let expected_map: BTreeMap<String, String> = expected
            .expected_files
            .iter()
            .map(|f| (f.path.clone(), f.sha256.clone()))
            .collect();
        assert_eq!(
            actual_map, expected_map,
            "case '{case_id}' output file map mismatch"
        );

        // 5. Absent paths.
        for absent in &expected.absent_paths {
            let target = output_dir.join(absent);
            assert!(
                !target.exists(),
                "case '{case_id}' expected '{absent}' to be absent"
            );
        }

        // 6. Outcomes sorted deterministically by (source_folder, file_name).
        let mut actual_outcomes = report.outcomes.clone();
        actual_outcomes.sort_by(|a, b| {
            a.source_folder
                .cmp(&b.source_folder)
                .then_with(|| a.file_name.cmp(&b.file_name))
        });

        let mut expected_outcomes = expected.expected_outcomes;
        expected_outcomes.sort_by(|a, b| {
            a.source_folder
                .cmp(&b.source_folder)
                .then_with(|| a.file_name.cmp(&b.file_name))
        });

        assert_eq!(
            actual_outcomes.len(),
            expected_outcomes.len(),
            "case '{case_id}' outcomes count"
        );
        for (act, exp) in actual_outcomes.iter().zip(expected_outcomes.iter()) {
            assert_eq!(act.file_name, exp.file_name, "case {case_id} file_name");
            assert_eq!(
                act.source_folder, exp.source_folder,
                "case {case_id} source_folder"
            );
            assert_eq!(act.matched, exp.matched, "case {case_id} matched");
            assert_eq!(
                act.date_source, exp.date_source,
                "case {case_id} date_source"
            );
            assert_eq!(
                act.is_duplicate, exp.is_duplicate,
                "case {case_id} is_duplicate"
            );
            assert_eq!(act.planned, exp.planned, "case {case_id} planned");
            assert!(
                act.error.is_none(),
                "case {case_id} unexpected error: {:?}",
                act.error
            );
        }

        // 7. Structural albums.json validation.
        if let Some(exp_albums) = expected.albums_json {
            let manifest_path = output_dir.join(ALBUMS_MANIFEST_FILE);
            assert!(
                manifest_path.is_file(),
                "case '{case_id}' missing albums.json"
            );
            let actual_raw = fs::read_to_string(&manifest_path).expect("read albums.json");
            let actual_manifest: ExpectedAlbumsJson =
                serde_json::from_str(&actual_raw).expect("parse albums.json");
            assert_eq!(actual_manifest.schema_version, exp_albums.schema_version);
            assert_eq!(actual_manifest.albums.len(), exp_albums.albums.len());
            for (act_a, exp_a) in actual_manifest.albums.iter().zip(exp_albums.albums.iter()) {
                assert_eq!(act_a.name, exp_a.name, "case {case_id} album name");
                assert_eq!(
                    act_a.files.len(),
                    exp_a.files.len(),
                    "case {case_id} album files len"
                );
                for (act_f, exp_f) in act_a.files.iter().zip(exp_a.files.iter()) {
                    assert_eq!(act_f.file_name, exp_f.file_name);
                    assert_eq!(act_f.path, exp_f.path);
                }
            }
        }
    }

    let _ = fs::remove_dir_all(&sandbox);
}
