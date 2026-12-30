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

/// Samsung phones append a trailer after the last MP4 box, which ExifTool
/// refuses to write around.
#[test]
fn a_video_with_a_trailer_is_tagged_and_keeps_the_trailer() {
    let Some(exiftool) = resolve_test_exiftool() else {
        return;
    };
    let root = std::env::temp_dir().join(format!("gphotos-v2-trailer-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let mut trailer = b"SEFHk\0\0\0\x06\0\0\0".to_vec();
    trailer.extend_from_slice(&[1; 80]);
    trailer.extend_from_slice(b"\x18\0\0\0SEFT");
    let mut video = minimal_mp4();
    video.extend_from_slice(b"\0\0\0\x10mdat12345678");
    video.extend_from_slice(&trailer);
    let zip_path = root.join("takeout.zip");
    create_zip(
        &zip_path,
        &[("Takeout/Google Photos/Misc/VID_20230815_142536.mp4", &video)],
    );

    let report = ProcessingPipeline::run(
        &ProcessingOptions {
            input_zips: vec![zip_path.to_string_lossy().into_owned()],
            output_directory: root.join("out").to_string_lossy().into_owned(),
            exiftool_path: Some(exiftool),
            write_metadata: true,
            ..ProcessingOptions::default()
        },
        None,
        None,
    )
    .unwrap();

    assert_eq!(report.errors, 0, "{:?}", report.error_messages);
    assert_eq!(report.metadata_written, 1);
    let dir = root.join("out/ALL_PHOTOS/2023/2023-08");
    let written = fs::read(dir.join("VID_20230815_142536.mp4")).unwrap();
    assert!(written.ends_with(&trailer), "trailer lost");
    assert_ne!(written, video, "date not written");
    assert_eq!(fs::read_dir(dir).unwrap().count(), 1, "temp file left");
    let _ = fs::remove_dir_all(root);
}

/// A date read from the file itself is already in it. Rewriting the file only
/// risks it: some cameras write EXIF that ExifTool cannot rewrite.
#[test]
fn a_photo_dated_by_its_own_exif_and_without_a_sidecar_is_left_untouched() {
    let Some(exiftool) = resolve_test_exiftool() else {
        return;
    };
    let root = std::env::temp_dir().join(format!("gphotos-v2-own-exif-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let photo_path = root.join("scan.jpg");
    fs::write(&photo_path, minimal_valid_jpeg()).unwrap();
    let status = Command::new(&exiftool)
        .args([
            "-overwrite_original",
            "-EXIF:DateTimeOriginal=2019:05:04 10:11:12",
        ])
        .arg(&photo_path)
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
    let photo = fs::read(&photo_path).unwrap();
    let zip_path = root.join("takeout.zip");
    create_zip(
        &zip_path,
        &[("Takeout/Google Photos/Misc/scan.jpg", &photo)],
    );

    let report = ProcessingPipeline::run(
        &ProcessingOptions {
            input_zips: vec![zip_path.to_string_lossy().into_owned()],
            output_directory: root.join("out").to_string_lossy().into_owned(),
            exiftool_path: Some(exiftool),
            write_metadata: true,
            ..ProcessingOptions::default()
        },
        None,
        None,
    )
    .unwrap();

    assert_eq!(report.errors, 0, "{:?}", report.error_messages);
    assert_eq!(report.metadata_written, 0);
    let written = fs::read(root.join("out/ALL_PHOTOS/2019/2019-05/scan.jpg")).unwrap();
    assert_eq!(written, photo);
    let _ = fs::remove_dir_all(root);
}

/// A 1x1 JPEG whose EXIF has tags out of order, and optionally a preview pointer
/// that leads past the end of the file, as some old cameras wrote.
fn jpeg_with_odd_exif(broken_preview: bool) -> Vec<u8> {
    fn entry(out: &mut Vec<u8>, tag: u16, kind: u16, count: u32, value: u32) {
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&value.to_le_bytes());
    }
    let mut entries = vec![(0x0103_u16, 3_u16, 6_u32)];
    if broken_preview {
        entries.insert(0, (0x0201, 4, 900_000));
        entries.insert(0, (0x0202, 4, 5000));
    } else {
        entries.insert(0, (0x0128, 3, 2));
    }
    let mut tiff = b"II*\0".to_vec();
    tiff.extend_from_slice(&8_u32.to_le_bytes());
    tiff.extend_from_slice(&u16::try_from(entries.len()).unwrap().to_le_bytes());
    for (tag, kind, value) in entries {
        entry(&mut tiff, tag, kind, 1, value);
    }
    tiff.extend_from_slice(&0_u32.to_le_bytes());

    let mut app1 = b"Exif\0\0".to_vec();
    app1.extend(tiff);
    let jpeg = minimal_valid_jpeg();
    let mut out = jpeg[..2].to_vec();
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&u16::try_from(app1.len() + 2).unwrap().to_be_bytes());
    out.extend(app1);
    out.extend_from_slice(&jpeg[2..]);
    out
}

fn run_one_photo(
    name: &str,
    photo: &[u8],
    exiftool: &str,
) -> (PathBuf, gphotos_core::ProcessingReport) {
    let root = std::env::temp_dir().join(format!("gphotos-v2-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let zip_path = root.join("takeout.zip");
    let sidecar = br#"{"photoTakenTime":{"timestamp":"1690000000"},
        "geoData":{"latitude":-31.7,"longitude":35.2,"altitude":-5.0}}"#;
    create_zip(
        &zip_path,
        &[
            ("Takeout/Google Photos/Misc/p.jpg", photo),
            ("Takeout/Google Photos/Misc/p.jpg.json", sidecar),
        ],
    );
    let report = ProcessingPipeline::run(
        &ProcessingOptions {
            input_zips: vec![zip_path.to_string_lossy().into_owned()],
            output_directory: root.join("out").to_string_lossy().into_owned(),
            exiftool_path: Some(exiftool.to_string()),
            write_metadata: true,
            ..ProcessingOptions::default()
        },
        None,
        None,
    )
    .unwrap();
    (root, report)
}

#[test]
fn a_photo_with_unwritable_exif_gets_its_date_and_location_as_xmp() {
    let Some(exiftool) = resolve_test_exiftool() else {
        return;
    };
    let photo = jpeg_with_odd_exif(true);
    let (root, report) = run_one_photo("xmp", &photo, &exiftool);

    assert_eq!(report.errors, 0, "{:?}", report.error_messages);
    assert_eq!(report.metadata_written, 1);
    let path = root.join("out/ALL_PHOTOS/2023/2023-07/p.jpg");
    let output = Command::new(&exiftool)
        .args([
            "-s3",
            "-n",
            "-XMP-exif:GPSLatitude",
            "-XMP-exif:GPSAltitudeRef",
        ])
        .arg("-XMP-exif:DateTimeOriginal")
        .arg(&path)
        .output()
        .unwrap();
    let tags = String::from_utf8_lossy(&output.stdout).replace('\r', "");
    let lines: Vec<_> = tags.lines().collect();
    assert_eq!(lines[..2], ["-31.7", "1"], "{tags}");
    assert!(lines[2].starts_with("2023:07:22"), "{tags}");
    // The camera's own EXIF block is carried over byte for byte.
    let written = fs::read(path).unwrap();
    let exif = &photo[2..photo.len() - (minimal_valid_jpeg().len() - 2)];
    assert!(written.windows(exif.len()).any(|w| w == exif));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn an_exiftool_warning_on_a_written_file_is_not_an_error() {
    let Some(exiftool) = resolve_test_exiftool() else {
        return;
    };
    let (root, report) = run_one_photo("warning", &jpeg_with_odd_exif(false), &exiftool);

    assert_eq!(report.errors, 0, "{:?}", report.error_messages);
    assert_eq!(report.metadata_written, 1);
    let _ = fs::remove_dir_all(root);
}
