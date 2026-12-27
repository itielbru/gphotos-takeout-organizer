use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use gphotos_core::exif_reader::try_read_exif_date;
use gphotos_core::DuplicateHandling;
use gphotos_core::{ProcessingOptions, ProcessingPipeline};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

fn resolve_test_exiftool() -> Option<String> {
    if let Ok(path) = std::env::var("GPHOTOS_TEST_EXIFTOOL") {
        let trimmed = path.trim();
        if !trimmed.is_empty() && Path::new(trimmed).is_file() {
            return Some(trimmed.to_string());
        }
    }
    if std::env::var("CI").is_ok() {
        panic!("GPHOTOS_TEST_EXIFTOOL must be set in CI so ExifTool integration tests execute");
    }
    None
}

/// Minimal valid 1x1 JPEG image that ExifTool accepts for EXIF/XMP writes.
fn minimal_valid_jpeg() -> Vec<u8> {
    vec![
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x00, 0x00,
        0x01, 0x00, 0x01, 0x00, 0x00, 0xFF, 0xDB, 0x00, 0x43, 0x00, 0x08, 0x06, 0x06, 0x07, 0x06,
        0x05, 0x08, 0x07, 0x07, 0x07, 0x09, 0x09, 0x08, 0x0A, 0x0C, 0x14, 0x0D, 0x0C, 0x0B, 0x0B,
        0x0C, 0x19, 0x12, 0x13, 0x0F, 0x14, 0x1D, 0x1A, 0x1F, 0x1E, 0x1D, 0x1A, 0x1C, 0x1C, 0x20,
        0x24, 0x2E, 0x27, 0x20, 0x22, 0x2C, 0x23, 0x1C, 0x1C, 0x28, 0x37, 0x29, 0x2C, 0x30, 0x31,
        0x34, 0x34, 0x34, 0x1F, 0x27, 0x39, 0x3D, 0x38, 0x32, 0x3C, 0x2E, 0x33, 0x34, 0x32, 0xFF,
        0xC0, 0x00, 0x0B, 0x08, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x11, 0x00, 0xFF, 0xC4, 0x00,
        0x14, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x09, 0xFF, 0xC4, 0x00, 0x14, 0x10, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xDA, 0x00, 0x08,
        0x01, 0x01, 0x00, 0x00, 0x3F, 0x00, 0xD2, 0xCF, 0x20, 0xFF, 0xD9,
    ]
}

fn create_zip(path: &Path, entries: &[(&str, &[u8])]) {
    let file = File::create(path).expect("create zip");
    let mut writer = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, data) in entries {
        writer.start_file(*name, opts).expect("start zip file");
        writer.write_all(data).expect("write zip entry");
    }
    writer.finish().expect("finish zip");
}

#[test]
fn writes_hebrew_filename_metadata_and_recovers_from_corrupt_file() {
    let Some(exiftool) = resolve_test_exiftool() else {
        return;
    };

    let root = std::env::temp_dir().join(format!("gphotos-v2-exiftool-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();

    let zip_path = root.join("takeout-exif.zip");
    let jpeg = minimal_valid_jpeg();
    // 2023-08-15T12:00:00Z -> Jerusalem UTC+3 = 2023-08-15 15:00:00
    let sidecar_hebrew = serde_json::json!({
        "photoTakenTime": { "timestamp": "1692100800" },
        "geoData": { "latitude": 31.7683, "longitude": 35.2137, "altitude": 750.0 },
        "description": "שורה ראשונה\nשורה שנייה",
        "favorited": true
    })
    .to_string();
    let sidecar_simple = serde_json::json!({
        "photoTakenTime": { "timestamp": "1692100800" },
        "geoData": { "latitude": 0.0, "longitude": 0.0 }
    })
    .to_string();

    create_zip(
        &zip_path,
        &[
            (
                "Takeout/Google Photos/Photos from 2023/corrupt.jpg",
                b"not-a-valid-jpeg-file",
            ),
            (
                "Takeout/Google Photos/Photos from 2023/corrupt.jpg.supplemental-metadata.json",
                sidecar_simple.as_bytes(),
            ),
            (
                "Takeout/Google Photos/Photos from 2023/טיול_אילת.jpg",
                &jpeg,
            ),
            (
                "Takeout/Google Photos/Photos from 2023/טיול_אילת.jpg.supplemental-metadata.json",
                sidecar_hebrew.as_bytes(),
            ),
        ],
    );

    let out_dir = root.join("out");
    let opts = ProcessingOptions {
        input_zips: vec![zip_path.to_string_lossy().into_owned()],
        output_directory: out_dir.to_string_lossy().into_owned(),
        exiftool_path: Some(exiftool.clone()),
        write_metadata: true,
        cpu_parallelism: 1,
        exiftool_parallelism: 1,
        fallback_time_zone: Some("Asia/Jerusalem".to_string()),
        ..ProcessingOptions::default()
    };

    let report = ProcessingPipeline::run(&opts, None, None).expect("pipeline run should complete");
    assert_eq!(report.total_media, 2);
    assert_eq!(
        report.metadata_written, 1,
        "valid Hebrew-named JPEG must be tagged after corrupt file fails"
    );
    assert!(
        report.errors >= 1,
        "corrupt JPEG must report a per-file error"
    );

    let hebrew_out: PathBuf = out_dir
        .join("ALL_PHOTOS")
        .join("2023")
        .join("2023-08")
        .join("טיול_אילת.jpg");
    assert!(hebrew_out.is_file());

    // Verify embedded DateTimeOriginal via pure-Rust EXIF reader.
    let exif_dt = try_read_exif_date(&hebrew_out).expect("DateTimeOriginal should be readable");
    assert_eq!(
        exif_dt.value.format("%Y:%m:%d %H:%M:%S").to_string(),
        "2023:08:15 15:00:00"
    );

    // Verify OffsetTimeOriginal, multiline Hebrew XMP description, and Rating via ExifTool read.
    // Pass args via `-@ -` UTF-8 stdin so Windows argv code-page mangling cannot corrupt Hebrew paths.
    let mut child = Command::new(&exiftool)
        .args(["-@", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn exiftool readback");
    {
        let mut stdin = child.stdin.take().expect("exiftool stdin");
        let argfile = format!(
            "-charset\nfilename=utf8\n-j\n-OffsetTimeOriginal\n-XMP-dc:Description\n-XMP:Rating\n{}\n",
            hebrew_out.display()
        );
        stdin
            .write_all(argfile.as_bytes())
            .expect("write exiftool argfile");
    }
    let output = child.wait_with_output().expect("wait exiftool readback");
    assert!(
        output.status.success(),
        "exiftool readback failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json_text = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&json_text).expect("parse exiftool json");
    let entry = &parsed[0];
    assert_eq!(entry["OffsetTimeOriginal"], "+03:00");
    assert_eq!(entry["Description"], "שורה ראשונה\nשורה שנייה");
    assert_eq!(entry["Rating"], 5);

    let _ = fs::remove_dir_all(&root);
}

/// An MP4 with just enough structure for ExifTool to write its dates.
fn minimal_mp4() -> Vec<u8> {
    fn boxed(name: &[u8], body: &[u8]) -> Vec<u8> {
        let mut out = u32::try_from(body.len() + 8)
            .unwrap()
            .to_be_bytes()
            .to_vec();
        out.extend_from_slice(name);
        out.extend_from_slice(body);
        out
    }
    let mut mvhd = vec![0_u8; 100];
    mvhd[12..16].copy_from_slice(&1000_u32.to_be_bytes()); // time scale
    mvhd[20..24].copy_from_slice(&0x0001_0000_u32.to_be_bytes()); // rate
    mvhd[96..100].copy_from_slice(&2_u32.to_be_bytes()); // next track
    let mut out = boxed(b"ftyp", b"isom\0\0\x02\0isommp42");
    out.extend(boxed(b"moov", &boxed(b"mvhd", &mvhd)));
    out
}

/// The stored QuickTime value is UTC whatever the computer's time zone is.
/// Run with `TZ=Asia/Jerusalem` to exercise the conversion.
#[test]
fn video_create_date_is_stored_as_the_utc_capture_time() {
    let Some(exiftool) = resolve_test_exiftool() else {
        return;
    };
    let root = std::env::temp_dir().join(format!("gphotos-v2-video-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let zip_path = root.join("takeout-video.zip");
    let sidecar = r#"{"photoTakenTime":{"timestamp":"1692100800"}}"#;
    create_zip(
        &zip_path,
        &[
            ("Photos from 2023/clip.mp4", &minimal_mp4()),
            (
                "Photos from 2023/clip.mp4.supplemental-metadata.json",
                sidecar.as_bytes(),
            ),
            ("Photos from 2023/VID_20230815_150000.mp4", &minimal_mp4()),
        ],
    );
    let out_dir = root.join("out");
    let opts = ProcessingOptions {
        input_zips: vec![zip_path.to_string_lossy().into_owned()],
        output_directory: out_dir.to_string_lossy().into_owned(),
        exiftool_path: Some(exiftool.clone()),
        cpu_parallelism: 1,
        exiftool_parallelism: 1,
        fallback_time_zone: Some("Asia/Jerusalem".to_string()),
        duplicate_handling: DuplicateHandling::KeepAll,
        ..ProcessingOptions::default()
    };
    let report = ProcessingPipeline::run(&opts, None, None).expect("run");
    assert_eq!(report.metadata_written, 2, "{:?}", report.error_messages);

    let stored = |name: &str, extra: &[&str]| {
        let output = Command::new(&exiftool)
            .args(extra)
            .args(["-s3", "-QuickTime:CreateDate"])
            .arg(out_dir.join("ALL_PHOTOS/2023/2023-08").join(name))
            .output()
            .expect("read back");
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    };
    assert_eq!(stored("clip.mp4", &[]), "2023:08:15 12:00:00");
    // A date taken from the filename is wall-clock time on this computer.
    assert!(
        stored("VID_20230815_150000.mp4", &["-api", "QuickTimeUTC=1"])
            .starts_with("2023:08:15 15:00:00")
    );
    let _ = fs::remove_dir_all(&root);
}
