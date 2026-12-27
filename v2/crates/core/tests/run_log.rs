use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use gphotos_core::{ProcessingOptions, ProcessingPipeline};
use zip::write::SimpleFileOptions;

const SIDECAR: &str = r#"{"photoTakenTime":{"timestamp":"1690000000"}}"#;

fn workspace(name: &str) -> (PathBuf, ProcessingOptions) {
    let root = std::env::temp_dir().join(format!("gphotos-log-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let zip_path = root.join("takeout-001.zip");
    let mut zip = zip::ZipWriter::new(File::create(&zip_path).unwrap());
    for (path, body) in [
        ("Photos from 2023/a.jpg", "a"),
        ("Photos from 2023/a.jpg.supplemental-metadata.json", SIDECAR),
    ] {
        zip.start_file(path, SimpleFileOptions::default()).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    let options = ProcessingOptions {
        input_zips: vec![text(&zip_path)],
        output_directory: text(&root.join("out")),
        write_metadata: false,
        log_path: Some(text(&root.join("logs").join("run.log"))),
        ..ProcessingOptions::default()
    };
    (root, options)
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[test]
fn log_records_version_each_file_and_the_summary() {
    let (root, options) = workspace("run");
    let report = ProcessingPipeline::run(&options, None, None).unwrap();
    let log = fs::read_to_string(root.join("logs/run.log")).unwrap();

    assert!(log.contains(gphotos_core::crate_version()), "{log}");
    assert!(log.contains("Photos from 2023/a.jpg"), "{log}");
    assert!(log.contains("a.jpg.supplemental-metadata.json"), "{log}");
    assert!(log.contains("date=Json"), "{log}");
    assert!(log.contains("total=1 matched=1"), "{log}");
    assert_eq!(report.errors, 0);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn log_records_the_error_that_stops_a_run() {
    let (root, options) = workspace("fatal");
    fs::write(root.join("takeout-001.zip"), b"not a zip").unwrap();

    assert!(ProcessingPipeline::run(&options, None, None).is_err());
    let log = fs::read_to_string(root.join("logs/run.log")).unwrap();
    assert!(log.contains("ERROR"), "{log}");
    assert!(log.contains("corrupt ZIP"), "{log}");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn unwritable_log_does_not_stop_the_run() {
    let (root, mut options) = workspace("unwritable");
    fs::write(root.join("blocker"), b"file, not a folder").unwrap();
    options.log_path = Some(text(&root.join("blocker").join("run.log")));

    let report = ProcessingPipeline::run(&options, None, None).unwrap();
    assert_eq!(report.total_media, 1);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn log_cannot_be_written_into_an_input_archive() {
    let (root, mut options) = workspace("collide");
    let before = fs::read(root.join("takeout-001.zip")).unwrap();
    options.log_path = Some(options.input_zips[0].clone());

    assert!(ProcessingPipeline::run(&options, None, None).is_err());
    assert_eq!(fs::read(root.join("takeout-001.zip")).unwrap(), before);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn a_second_run_reports_what_it_skipped_and_a_preview_writes_nothing() {
    let (root, options) = workspace("again");
    let preview = ProcessingOptions {
        dry_run: true,
        ..options.clone()
    };
    ProcessingPipeline::run(&preview, None, None).unwrap();
    assert!(!root.join("out").exists());

    let first = ProcessingPipeline::run(&options, None, None).unwrap();
    let second = ProcessingPipeline::run(&options, None, None).unwrap();
    assert_eq!(first.already_done, 0);
    assert_eq!(second.already_done, 1);
    assert_eq!(second.total_media, 1);
    assert!(second.outcomes.is_empty());
    let _ = fs::remove_dir_all(root);
}
