use std::fs::{self, File};
use std::io::Write;

use gphotos_core::{ProcessingOptions, ProcessingPipeline};
use zip::write::SimpleFileOptions;

/// A Takeout ZIP stamps every entry with the time of the export, not of the photo.
#[test]
fn the_export_time_is_not_used_as_a_capture_date() {
    let root = std::env::temp_dir().join(format!("gphotos-undated-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let zip_path = root.join("takeout-001.zip");
    let mut zip = zip::ZipWriter::new(File::create(&zip_path).unwrap());
    let exported = zip::DateTime::from_date_and_time(2026, 12, 23, 9, 57, 20).unwrap();
    let options = SimpleFileOptions::default().last_modified_time(exported);
    zip.start_file("Takeout/Google Photos/Trip/scan.jpg", options)
        .unwrap();
    zip.write_all(b"a").unwrap();
    zip.finish().unwrap();

    let report = ProcessingPipeline::run(
        &ProcessingOptions {
            input_zips: vec![zip_path.to_string_lossy().into_owned()],
            output_directory: root.join("out").to_string_lossy().into_owned(),
            write_metadata: false,
            ..ProcessingOptions::default()
        },
        None,
        None,
    )
    .unwrap();

    assert_eq!(report.outcomes[0].date_source, None);
    assert!(root.join("out/ALL_PHOTOS/Undated/scan.jpg").is_file());
    let _ = fs::remove_dir_all(root);
}
