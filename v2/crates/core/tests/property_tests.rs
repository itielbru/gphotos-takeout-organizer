use std::fs;
use std::sync::atomic::AtomicBool;

use gphotos_core::dates::parse_date_from_filename;
use gphotos_core::matching::{normalize_to_key, recover_media_name_from_sidecar};
use gphotos_core::paths::sanitize_album;
use gphotos_core::{
    expand_input_paths, validate_auxiliary_path, validate_options, write_report_csv,
    write_report_json, FileOutcome, ProcessingOptions, ProcessingPipeline, ProcessingProgress,
    ProcessingReport,
};
use proptest::prelude::*;

proptest! {
    #[test]
    fn normalizers_never_panic_on_arbitrary_unicode(input in "\\PC{0,120}") {
        let recovered = recover_media_name_from_sidecar(&input);
        let _ = normalize_to_key(&recovered);
        let _ = normalize_to_key(&input);
        let _ = parse_date_from_filename(&input);
    }

    #[test]
    fn sanitize_album_always_returns_safe_non_empty_name(folder in "\\PC{0,120}") {
        let safe = sanitize_album(&folder);
        prop_assert!(!safe.trim().is_empty());
        prop_assert!(!safe.ends_with('.'));
        prop_assert!(!safe.ends_with(' '));
        prop_assert!(!safe.contains('/'));
        prop_assert!(!safe.contains('\\'));
    }
}

#[test]
fn expand_input_paths_handles_nested_folders_empty_folders_and_non_zips() {
    let root = std::env::temp_dir().join(format!("gphotos-v2-expand-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let nested = root.join("takeout").join("sub");
    let empty_dir = root.join("empty");
    fs::create_dir_all(&nested).unwrap();
    fs::create_dir_all(&empty_dir).unwrap();

    let z1 = root.join("takeout").join("part-1.zip");
    let z2 = nested.join("PART-2.ZIP");
    let txt = root.join("notes.txt");
    let inner_txt = nested.join("ignore-me.txt");
    fs::write(&z1, b"zip1").unwrap();
    fs::write(&z2, b"zip2").unwrap();
    fs::write(&txt, b"hello").unwrap();
    fs::write(&inner_txt, b"ignored").unwrap();

    let res = expand_input_paths(&[root.join("takeout"), empty_dir.clone(), txt.clone()]);
    assert_eq!(res.zips.len(), 2);
    assert_eq!(res.rejected, vec![empty_dir, txt]);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn report_exporters_write_valid_json_and_bom_csv() {
    let root = std::env::temp_dir().join(format!("gphotos-v2-report-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();

    let report = ProcessingReport {
        already_done: 0,
        total_media: 1,
        matched: 1,
        outcomes: vec![FileOutcome {
            file_name: "טיול, \"אילת\".jpg".to_string(),
            source_folder: "Takeout/Google Photos/Photos from 2023".to_string(),
            matched: true,
            date_source: Some("Json".to_string()),
            destination_path: Some("ALL_PHOTOS/2023/2023-08/טיול.jpg".to_string()),
            metadata_written: true,
            is_duplicate: false,
            planned: false,
            error: None,
        }],
        ..ProcessingReport::default()
    };

    let json_path = root.join("sub").join("report.json");
    let csv_path = root.join("sub").join("report.csv");
    write_report_json(&report, &json_path).unwrap();
    write_report_csv(&report, &csv_path).unwrap();

    let parsed: ProcessingReport =
        serde_json::from_str(&fs::read_to_string(&json_path).unwrap()).unwrap();
    assert_eq!(parsed.total_media, 1);
    assert_eq!(parsed.outcomes.len(), 1);

    let csv = fs::read_to_string(&csv_path).unwrap();
    assert!(csv.starts_with('\u{FEFF}'));
    assert!(csv.contains("\"טיול, \"\"אילת\"\".jpg\""));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn validation_rejects_missing_inputs_bad_tz_and_colliding_report() {
    let empty = ProcessingOptions::default();
    assert!(validate_options(&empty).is_err());

    let bad_tz = ProcessingOptions {
        input_zips: vec!["nonexistent.zip".to_string()],
        output_directory: "out".to_string(),
        fallback_time_zone: Some("Mars/Olympus_Mons".to_string()),
        ..ProcessingOptions::default()
    };
    assert!(validate_options(&bad_tz).is_err());

    assert!(validate_auxiliary_path(
        &["takeout-001.zip".to_string()],
        std::path::Path::new("takeout-001.zip")
    )
    .is_err());

    let p = ProcessingProgress {
        phase: "Processing",
        total: 10,
        processed: 5,
        current_file: Some("a.jpg".to_string()),
        errors: 0,
        elapsed_seconds: 2.0,
    };
    assert!((p.fraction() - 0.5).abs() < 1e-6);
    assert!((p.items_per_second() - 2.5).abs() < 1e-6);
    assert!((p.eta_seconds().unwrap() - 2.0).abs() < 1e-6);

    let cancel = AtomicBool::new(true);
    let cases_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("tests")
        .join("parity")
        .join("cases")
        .join("01-multipart-cross-archive")
        .join("input")
        .join("takeout-001.zip");
    if cases_dir.is_file() {
        let out_dir =
            std::env::temp_dir().join(format!("gphotos-v2-cancel-{}", std::process::id()));
        let _ = fs::remove_dir_all(&out_dir);
        let opts = ProcessingOptions {
            input_zips: vec![cases_dir.to_string_lossy().into_owned()],
            output_directory: out_dir.to_string_lossy().into_owned(),
            write_metadata: false,
            cpu_parallelism: 1,
            ..ProcessingOptions::default()
        };
        let rep = ProcessingPipeline::run(&opts, Some(&cancel), None).unwrap();
        assert!(rep.cancelled);
        assert_eq!(rep.outcomes.len(), 0);
        let _ = fs::remove_dir_all(&out_dir);
    }
}
