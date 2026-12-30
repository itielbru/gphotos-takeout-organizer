use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use gphotos_core::{ProcessingOptions, ProcessingPipeline};
use zip::write::SimpleFileOptions;

fn files_under(dir: &Path) -> usize {
    fs::read_dir(dir).map_or(0, |entries| {
        entries
            .map(|entry| {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    files_under(&path)
                } else {
                    1
                }
            })
            .sum()
    })
}

/// Takeout lists an archived photo in its year folder too. It was archived to get
/// it out of the main library, so the one copy kept is the one in Archive.
#[test]
fn an_archived_photo_is_kept_only_in_archive() {
    for (name, parallelism) in [("Archive", 1), ("ארכיון", 8)] {
        let root = std::env::temp_dir().join(format!(
            "gphotos-archive-{parallelism}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let zip_path = root.join("takeout-001.zip");
        let mut zip = zip::ZipWriter::new(File::create(&zip_path).unwrap());
        for folder in ["Photos from 2023", "Trip", name] {
            for i in 0..20 {
                zip.start_file(format!("{folder}/{i}.jpg"), SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(format!("photo {i}").as_bytes()).unwrap();
            }
        }
        zip.finish().unwrap();

        let report = ProcessingPipeline::run(
            &ProcessingOptions {
                input_zips: vec![zip_path.to_string_lossy().into_owned()],
                output_directory: root.join("out").to_string_lossy().into_owned(),
                write_metadata: false,
                cpu_parallelism: parallelism,
                ..ProcessingOptions::default()
            },
            None,
            None,
        )
        .unwrap();

        assert_eq!(report.errors, 0, "{:?}", report.error_messages);
        assert_eq!(report.duplicates, 40);
        assert_eq!(files_under(&root.join("out/ALL_PHOTOS")), 0, "{name}");
        assert_eq!(fs::read_dir(root.join("out/Archive")).unwrap().count(), 20);
        // The album still has its photos.
        assert_eq!(
            fs::read(root.join("out/Albums/Trip/7.jpg")).unwrap(),
            b"photo 7"
        );
        let _ = fs::remove_dir_all(root);
    }
}
