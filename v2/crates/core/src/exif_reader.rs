use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use chrono::{Datelike, NaiveDateTime};
use exif::{In, Tag, Value};

use crate::dates::ExifDate;

/// Reads embedded EXIF capture dates (`DateTimeOriginal`, falling back to
/// `DateTimeDigitized`) from an image file on disk. Never panics or fails the run;
/// unreadable or dateless files return `None`.
#[must_use]
pub fn try_read_exif_date(path: &Path) -> Option<ExifDate> {
    let file = File::open(path).ok()?;
    let mut reader = BufReader::new(file);
    let exif_data = exif::Reader::new().read_from_container(&mut reader).ok()?;

    for tag in [Tag::DateTimeOriginal, Tag::DateTimeDigitized] {
        if let Some(field) = exif_data.get_field(tag, In::PRIMARY) {
            if let Some(dt) = parse_exif_field(&field.value) {
                if is_plausible(dt) {
                    return Some(ExifDate {
                        value: dt,
                        is_utc: false,
                    });
                }
            }
        }
    }
    None
}

fn parse_exif_field(value: &Value) -> Option<NaiveDateTime> {
    let Value::Ascii(items) = value else {
        return None;
    };
    let bytes = items.first()?;
    let raw = std::str::from_utf8(bytes)
        .ok()?
        .trim_end_matches('\0')
        .trim();
    NaiveDateTime::parse_from_str(raw, "%Y:%m:%d %H:%M:%S").ok()
}

fn is_plausible(dt: NaiveDateTime) -> bool {
    (1971..=2100).contains(&dt.year())
}
