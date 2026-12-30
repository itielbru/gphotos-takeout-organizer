# Shared Golden Parity Fixtures

Language-independent golden test suite for **GPhotos Takeout Organizer** (`C#` v1 and `Rust` v2).
Both implementations run the exact same synthetic Takeout ZIP inputs under `cases/<case-id>/input/*.zip`
and verify their outputs against `cases/<case-id>/expected.json`.

## Directory Layout

```text
tests/parity/
  .gitattributes          # Marks *.zip as binary
  README.md               # This document
  cases/
    01-multipart-cross-archive/
      input/
        takeout-001.zip
        takeout-002.zip
      expected.json
    ...
    13-hebrew-unicode-and-input-protection/
      input/
        takeout-001.zip
      expected.json
```

## Runner Requirements

To keep fixtures portable and OS-independent without external tools or elevated privileges:

- **No ExifTool required**: runners execute with `writeMetadata: false` (`exifToolPath: null`).
- **Deterministic ordering**: runners execute with `cpuParallelism = 1` so duplicate filename resolution (`KeepAll`) and dedup owner claims (`KeepBest`) are 100% deterministic.
- **Link strategy agnostic**: `Albums/*` entries under `AlbumStrategy = "Shortcut"` are validated by existence and SHA-256 content rather than link type (symlink vs. hardlink vs. copy fallback).
- **Read-only inputs**: input `.zip` files must never be mutated during a test run.

## `expected.json` Schema (`schemaVersion: 1`)

```json
{
  "schemaVersion": 1,
  "id": "<case-id>",
  "options": {
    "inputZips": ["takeout-001.zip"],
    "outputStructure": "YearMonth",
    "albumStrategy": "Shortcut",
    "duplicateHandling": "KeepBest",
    "fallbackTimeZone": "Asia/Jerusalem",
    "useExifFallback": true,
    "dryRun": false
  },
  "report": {
    "totalMedia": 0,
    "skippedNonMedia": 0,
    "matched": 0,
    "unmatched": 0,
    "duplicates": 0,
    "metadataWritten": 0,
    "specialFolderItems": 0,
    "errors": 0,
    "dryRun": false
  },
  "expectedFiles": [
    { "path": "ALL_PHOTOS/2023/2023-08/IMG_1234.jpg", "sha256": "<UPPER_HEX>" }
  ],
  "absentPaths": ["ALL_PHOTOS/2023/2023-08/README"],
  "expectedOutcomes": [
    {
      "fileName": "IMG_1234.jpg",
      "sourceFolder": "Takeout/Google Photos/Photos from 2023",
      "matched": true,
      "dateSource": "Json",
      "isDuplicate": false,
      "planned": false
    }
  ],
  "albumsJson": null
}
```

### Field Rules

- `options.inputZips`: relative filenames under `cases/<case-id>/input/`, passed to the pipeline in the listed order.
- `options.outputStructure`: `"YearMonth"`, `"Albums"`, or `"Flat"`.
- `options.albumStrategy`: `"Shortcut"`, `"Duplicate"`, `"JsonManifest"`, or `"Nothing"`.
- `options.duplicateHandling`: `"KeepBest"` or `"KeepAll"`.
- `expectedFiles`: exact set of files expected in the output directory, using forward slashes `/` relative to the output root and uppercase 64-character SHA-256 hex digests:
  - `.gphotos-resume.log` is **explicitly excluded** from `expectedFiles` (it is created by `ResumeJournal.Open` even when `dryRun: true`).
  - `albums.json` is **excluded** from `expectedFiles` when `albumsJson` is non-null, because `generatedAtUtc` varies per run; instead, `albums.json` is validated structurally via `albumsJson`.
- `absentPaths`: relative paths (files or directories) that must **not** exist under the output root after the run.
- `expectedOutcomes`: per-media outcomes. Because parallel bags can emit outcomes in arbitrary order, runners should sort both actual and expected outcomes deterministically (e.g. by `(sourceFolder, fileName)`) before comparing.
  - `dateSource`: `"Json"`, `"Exif"`, `"Filename"`, `"AlbumFolder"`, `"FileModified"`, or `null` (for `DateSource.None`).
- `expected.v2.json`: optional. Where v2 deliberately differs from v1, the Rust runner reads this file instead of `expected.json`. Case 03 has one: v2 does not use the ZIP entry's modified time as a capture date, because Takeout stamps it with the time of the export.
- `albumsJson`: `null` unless `albumStrategy == "JsonManifest"`, in which case it specifies the expected `schemaVersion` (`1`) and `albums` array (`name` + `files` with `fileName` and forward-slash relative `path`).

## Cases Summary

1. `01-multipart-cross-archive`: Media and JSON sidecars split across `takeout-001.zip` and `takeout-002.zip` in both directions.
2. `02-truncated-sidecars-variants`: Full/truncated `.supplemental-metadata.json` variants, legacy `.jpg.json`, `-edited(1)`, `(1)-edited`, and Live/Motion Photo (`MVIMG_8.jpg` + `MVIMG_8.MP`).
3. `03-dates-and-timezone-dst`: All date resolution tiers (`Json`, `Exif`, `Filename`, `AlbumFolder`, `FileModified`, `null`) plus winter/summer DST month-boundary localization and `0/0` GPS fallback timezone.
4. `04-dedup-and-albums-shortcut`: SHA-256 deduplication, trailing-dot album sanitization (`Trip 2023.`), and album-first dedup race ordering (`AlbumFirst`).
5. `05-albums-duplicate`: `AlbumStrategy = "Duplicate"` writing physical copies to `ALL_PHOTOS/` and `Albums/`.
6. `06-albums-json-manifest`: `AlbumStrategy = "JsonManifest"` validating `albums.json` structurally via `albumsJson`.
7. `07-albums-nothing`: `AlbumStrategy = "Nothing"` producing no `Albums/` directory or manifest.
8. `08-structure-albums`: `OutputStructure = "Albums"` preserving album folders directly at output root.
9. `09-structure-flat`: `OutputStructure = "Flat"` flattening all media into `ALL_PHOTOS/`.
10. `10-duplicates-keepall`: `DuplicateHandling = "KeepAll"` retaining colliding copies with `" (1)"`, `" (2)"` suffixes.
11. `11-special-folders-and-nonmedia`: `Archive/`, `Trash/`, `Bin/`, `Locked Folder/`, and non-media skipping (`notes.txt`, `README`).
12. `12-dry-run`: `dryRun = true` producing planned outcomes and zero media/album outputs.
13. `13-hebrew-unicode-and-input-protection`: Hebrew folder/file/metadata UTF-8 handling and path-traversal leaf containment (`../../safe_leaf.jpg`).
