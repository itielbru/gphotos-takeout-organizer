use std::fs::{self, File};
use std::io::Write;
use std::time::{Duration, UNIX_EPOCH};

use gphotos_core::{ProcessingOptions, ProcessingPipeline};
use zip::write::SimpleFileOptions;

/// Explorer and most viewers sort by the modified time, so it is the capture time.
#[test]
fn the_modified_time_of_each_file_is_its_capture_time() {
    let root = std::env::temp_dir().join(format!("gphotos-mtime-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let zip_path = root.join("takeout-001.zip");
    let mut zip = zip::ZipWriter::new(File::create(&zip_path).unwrap());
    for (name, body) in [
        ("Photos from 2023/a.jpg", "a"),
        (
            "Photos from 2023/a.jpg.json",
            r#"{"photoTakenTime":{"timestamp":"1690000000"}}"#,
        ),
        // No sidecar: the name holds a wall-clock time.
        ("Trip/IMG_20220410_091500.jpg", "b"),
    ] {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();

    ProcessingPipeline::run(
        &ProcessingOptions {
            input_zips: vec![zip_path.to_string_lossy().into_owned()],
            output_directory: root.join("out").to_string_lossy().into_owned(),
            write_metadata: false,
            fallback_time_zone: Some("Asia/Jerusalem".to_string()),
            ..ProcessingOptions::default()
        },
        None,
        None,
    )
    .unwrap();

    let modified = |path: &str| {
        fs::metadata(root.join("out/ALL_PHOTOS").join(path))
            .unwrap()
            .modified()
            .unwrap()
    };
    let at = |seconds| UNIX_EPOCH + Duration::from_secs(seconds);
    assert_eq!(modified("2023/2023-07/a.jpg"), at(1_690_000_000));
    // 2022-04-10 09:15:00 in Jerusalem (+03:00).
    assert_eq!(
        modified("2022/2022-04/IMG_20220410_091500.jpg"),
        at(1_649_571_300)
    );
    let _ = fs::remove_dir_all(root);
}
