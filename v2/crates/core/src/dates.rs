use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use chrono::{DateTime, NaiveDate, NaiveDateTime, Offset, TimeZone, Utc};
use chrono_tz::Tz;
use tzf_rs::DefaultFinder;

use crate::models::{TakeoutGeo, TakeoutJson};

/// Source tier that produced a capture timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateSource {
    Json,
    Exif,
    Filename,
    AlbumFolder,
    None,
}

impl DateSource {
    #[must_use]
    pub fn as_str(self) -> Option<&'static str> {
        match self {
            Self::Json => Some("Json"),
            Self::Exif => Some("Exif"),
            Self::Filename => Some("Filename"),
            Self::AlbumFolder => Some("AlbumFolder"),
            Self::None => None,
        }
    }
}

/// Embedded EXIF or QuickTime date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExifDate {
    pub value: NaiveDateTime,
    pub is_utc: bool,
}

/// Resolved capture date along with its tier and UTC/local semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedDate {
    pub value: Option<NaiveDateTime>,
    pub source: DateSource,
    pub is_utc: bool,
}

impl ResolvedDate {
    pub const NONE: Self = Self {
        value: None,
        source: DateSource::None,
        is_utc: false,
    };

    #[must_use]
    pub fn has_value(self) -> bool {
        self.source != DateSource::None && self.value.is_some()
    }
}

/// Resolves capture time following the 4-tier priority hierarchy:
/// JSON -> EXIF -> Filename -> Album folder year.
///
/// The ZIP entry's modified time is not a tier: Takeout stamps it with the time
/// of the export.
#[must_use]
pub fn resolve_date(
    file_name: &str,
    json: Option<&TakeoutJson>,
    exif: Option<ExifDate>,
    folder: Option<&str>,
) -> ResolvedDate {
    if let Some(utc) = json.and_then(TakeoutJson::captured_utc) {
        return ResolvedDate {
            value: Some(utc.naive_utc()),
            source: DateSource::Json,
            is_utc: true,
        };
    }

    if let Some(e) = exif {
        return ResolvedDate {
            value: Some(e.value),
            source: DateSource::Exif,
            is_utc: e.is_utc,
        };
    }

    if let Some(dt) = parse_date_from_filename(file_name) {
        return ResolvedDate {
            value: Some(dt),
            source: DateSource::Filename,
            is_utc: false,
        };
    }

    if let Some(dt) = folder.and_then(parse_year_from_folder) {
        return ResolvedDate {
            value: Some(dt),
            source: DateSource::AlbumFolder,
            is_utc: false,
        };
    }

    ResolvedDate::NONE
}

/// Parses capture dates embedded in filenames:
/// - Compact datetime: `IMG_20230815_142536`, `PXL_20230815-142536`
/// - Dashed datetime: `Screenshot_2023-08-15-14-25-36`
/// - Compact date-only: `IMG-20230815-WA0001`
#[must_use]
pub fn parse_date_from_filename(file_name: &str) -> Option<NaiveDateTime> {
    let bytes = file_name.as_bytes();
    if let Some(dt) = scan_compact_datetime(bytes) {
        return Some(dt);
    }
    if let Some(dt) = scan_dashed_datetime(bytes) {
        return Some(dt);
    }
    scan_compact_date_only(bytes)
}

fn scan_compact_datetime(b: &[u8]) -> Option<NaiveDateTime> {
    if b.len() < 15 {
        return None;
    }
    for i in 0..=b.len() - 15 {
        if i > 0 && b[i - 1].is_ascii_digit() {
            continue;
        }
        if b[i] == b'2'
            && b[i + 1] == b'0'
            && is_digits(&b[i..i + 8])
            && (b[i + 8] == b'_' || b[i + 8] == b'-')
            && is_digits(&b[i + 9..i + 15])
        {
            if let Some(dt) = build_dt(
                parse_u32(&b[i..i + 4])?,
                parse_u32(&b[i + 4..i + 6])?,
                parse_u32(&b[i + 6..i + 8])?,
                parse_u32(&b[i + 9..i + 11])?,
                parse_u32(&b[i + 11..i + 13])?,
                parse_u32(&b[i + 13..i + 15])?,
            ) {
                return Some(dt);
            }
        }
    }
    None
}

fn scan_dashed_datetime(b: &[u8]) -> Option<NaiveDateTime> {
    if b.len() < 19 {
        return None;
    }
    for i in 0..=b.len() - 19 {
        if i > 0 && b[i - 1].is_ascii_digit() {
            continue;
        }
        if b[i] == b'2'
            && b[i + 1] == b'0'
            && is_digits(&b[i..i + 4])
            && b[i + 4] == b'-'
            && is_digits(&b[i + 5..i + 7])
            && b[i + 7] == b'-'
            && is_digits(&b[i + 8..i + 10])
            && matches!(b[i + 10], b'-' | b'_' | b' ')
            && is_digits(&b[i + 11..i + 13])
            && matches!(b[i + 13], b'-' | b':')
            && is_digits(&b[i + 14..i + 16])
            && matches!(b[i + 16], b'-' | b':')
            && is_digits(&b[i + 17..i + 19])
        {
            if let Some(dt) = build_dt(
                parse_u32(&b[i..i + 4])?,
                parse_u32(&b[i + 5..i + 7])?,
                parse_u32(&b[i + 8..i + 10])?,
                parse_u32(&b[i + 11..i + 13])?,
                parse_u32(&b[i + 14..i + 16])?,
                parse_u32(&b[i + 17..i + 19])?,
            ) {
                return Some(dt);
            }
        }
    }
    None
}

fn scan_compact_date_only(b: &[u8]) -> Option<NaiveDateTime> {
    if b.len() < 8 {
        return None;
    }
    for i in 0..=b.len() - 8 {
        if i > 0 && b[i - 1].is_ascii_digit() {
            continue;
        }
        if i + 8 < b.len() && b[i + 8].is_ascii_digit() {
            continue;
        }
        if b[i] == b'2' && b[i + 1] == b'0' && is_digits(&b[i..i + 8]) {
            if let Some(dt) = build_dt(
                parse_u32(&b[i..i + 4])?,
                parse_u32(&b[i + 4..i + 6])?,
                parse_u32(&b[i + 6..i + 8])?,
                0,
                0,
                0,
            ) {
                return Some(dt);
            }
        }
    }
    None
}

fn parse_year_from_folder(folder: &str) -> Option<NaiveDateTime> {
    let b = folder.as_bytes();
    if b.len() < 4 {
        return None;
    }
    for i in 0..=b.len() - 4 {
        let before_ok = i == 0 || matches!(b[i - 1], b' ' | b'/' | b'\\');
        let after_ok = i + 4 == b.len() || matches!(b[i + 4], b' ' | b'/' | b'\\');
        if before_ok && after_ok && b[i] == b'2' && b[i + 1] == b'0' && is_digits(&b[i..i + 4]) {
            let year = parse_u32(&b[i..i + 4])?;
            if (1990..=2100).contains(&year) {
                return build_dt(year, 1, 1, 0, 0, 0);
            }
        }
    }
    None
}

fn is_digits(s: &[u8]) -> bool {
    s.iter().all(u8::is_ascii_digit)
}

fn parse_u32(s: &[u8]) -> Option<u32> {
    std::str::from_utf8(s).ok()?.parse::<u32>().ok()
}

fn build_dt(
    year: u32,
    month: u32,
    day: u32,
    hour: u32,
    min: u32,
    sec: u32,
) -> Option<NaiveDateTime> {
    let date = NaiveDate::from_ymd_opt(year as i32, month, day)?;
    date.and_hms_opt(hour, min, sec)
}

/// Resolves GPS coordinates (or fallback IANA timezone) to local wall-clock time.
pub struct TimezoneResolver {
    fallback: Option<Tz>,
    geo_cache: Mutex<HashMap<(i32, i32), Option<Tz>>>,
}

fn shared_finder() -> &'static DefaultFinder {
    static FINDER: OnceLock<DefaultFinder> = OnceLock::new();
    FINDER.get_or_init(DefaultFinder::new)
}

impl TimezoneResolver {
    #[must_use]
    pub fn new(fallback_iana: Option<&str>) -> Self {
        let fallback = fallback_iana
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .and_then(|id| id.parse::<Tz>().ok());
        Self {
            fallback,
            geo_cache: Mutex::new(HashMap::new()),
        }
    }

    #[must_use]
    pub fn resolve_zone(&self, geo: Option<&TakeoutGeo>) -> Option<Tz> {
        if let Some(g) = geo.filter(|g| g.is_present()) {
            let key = (
                (g.latitude * 100.0).round() as i32,
                (g.longitude * 100.0).round() as i32,
            );
            if let Ok(cache) = self.geo_cache.lock() {
                if let Some(Some(tz)) = cache.get(&key).copied() {
                    return Some(tz);
                }
            }
            let lat = f64::from(key.0) / 100.0;
            let lon = f64::from(key.1) / 100.0;
            let tz_name = shared_finder().get_tz_name(lon, lat);
            let parsed = if tz_name.is_empty() {
                None
            } else {
                tz_name.parse::<Tz>().ok()
            };
            if let Ok(mut cache) = self.geo_cache.lock() {
                cache.insert(key, parsed);
            }
            if parsed.is_some() {
                return parsed;
            }
        }
        self.fallback
    }

    /// The instant a wall-clock time in the fallback zone stands for. A time the
    /// zone skips or has no zone at all is taken as UTC.
    #[must_use]
    pub fn local_to_utc(&self, local: NaiveDateTime) -> DateTime<Utc> {
        self.fallback
            .and_then(|tz| tz.from_local_datetime(&local).earliest())
            .map_or_else(|| Utc.from_utc_datetime(&local), |t| t.with_timezone(&Utc))
    }

    /// Converts a UTC `NaiveDateTime` into local wall-clock `NaiveDateTime`.
    #[must_use]
    pub fn resolve_local(
        &self,
        utc_naive: NaiveDateTime,
        geo: Option<&TakeoutGeo>,
    ) -> NaiveDateTime {
        self.resolve_local_with_offset(utc_naive, geo).0
    }

    /// Converts a UTC `NaiveDateTime` into `(local_naive, offset_seconds)`.
    #[must_use]
    pub fn resolve_local_with_offset(
        &self,
        utc_naive: NaiveDateTime,
        geo: Option<&TakeoutGeo>,
    ) -> (NaiveDateTime, i32) {
        let utc_dt = Utc.from_utc_datetime(&utc_naive);
        match self.resolve_zone(geo) {
            Some(tz) => {
                let local = utc_dt.with_timezone(&tz);
                let offset_secs = local.offset().fix().local_minus_utc();
                (local.naive_local(), offset_secs)
            }
            None => (utc_naive, 0),
        }
    }
}

/// Formats a UTC offset in seconds as `+HH:MM` or `-HH:MM`.
#[must_use]
pub fn format_offset_seconds(offset_secs: i32) -> String {
    let sign = if offset_secs < 0 { '-' } else { '+' };
    let abs = offset_secs.unsigned_abs();
    let hours = abs / 3600;
    let mins = (abs % 3600) / 60;
    format!("{sign}{hours:02}:{mins:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_dst_month_boundaries_in_jerusalem() {
        let resolver = TimezoneResolver::new(Some("Asia/Jerusalem"));
        let jlm = TakeoutGeo {
            latitude: 31.7683,
            longitude: 35.2137,
            altitude: 0.0,
        };

        // 2023-01-31T22:30:00Z -> UTC+2 = 2023-02-01 00:30
        let winter = DateTime::<Utc>::from_timestamp(1_675_204_200, 0)
            .unwrap()
            .naive_utc();
        let local_winter = resolver.resolve_local(winter, Some(&jlm));
        assert_eq!(local_winter.format("%Y-%m").to_string(), "2023-02");

        // 2023-06-30T21:30:00Z -> UTC+3 = 2023-07-01 00:30
        let summer = DateTime::<Utc>::from_timestamp(1_688_160_600, 0)
            .unwrap()
            .naive_utc();
        let local_summer = resolver.resolve_local(summer, Some(&jlm));
        assert_eq!(local_summer.format("%Y-%m").to_string(), "2023-07");
    }

    #[test]
    fn parses_filename_and_folder_dates() {
        let dt = parse_date_from_filename("IMG_20220410_091500.jpg").unwrap();
        assert_eq!(
            dt.format("%Y-%m-%d %H:%M:%S").to_string(),
            "2022-04-10 09:15:00"
        );

        let folder_dt = parse_year_from_folder("Takeout/Google Photos/Photos from 2020").unwrap();
        assert_eq!(folder_dt.format("%Y-%m-%d").to_string(), "2020-01-01");
    }
}
