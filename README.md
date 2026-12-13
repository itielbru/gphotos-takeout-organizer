<div align="center">

# Google Photos Takeout Organizer

**Re-merge Google Photos Takeout metadata back into your photos — correct dates, timezones, duplicates, and albums — and get a clean, organized library.**

[English](README.md) · [עברית](README.he.md)

[![CI](https://github.com/itielbru/gphotos-takeout-organizer/actions/workflows/ci.yml/badge.svg)](https://github.com/itielbru/gphotos-takeout-organizer/actions/workflows/ci.yml)
[![codecov](https://codecov.io/gh/itielbru/gphotos-takeout-organizer/branch/main/graph/badge.svg)](https://codecov.io/gh/itielbru/gphotos-takeout-organizer)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Latest release](https://img.shields.io/github/v/release/itielbru/gphotos-takeout-organizer?include_prereleases&sort=semver)](https://github.com/itielbru/gphotos-takeout-organizer/releases)
[![.NET 9](https://img.shields.io/badge/.NET-9.0-512BD4)](https://dotnet.microsoft.com/)

<img src="docs/assets/hero.png" alt="Google Photos Takeout Organizer — wizard" width="760">

</div>

## What it does

Google Photos Takeout exports your library as ZIPs where the real metadata lives in
sidecar `.json` files **next to** each photo, not inside it. Most importers ignore those
files, so you end up with wrong dates and lost descriptions. This tool fixes that:

- **Metadata re-merge** — writes the original date, GPS, and description from the Takeout
  JSON back **into** each file's EXIF/XMP (via ExifTool), so any photo app reads them correctly.
- **Timezone-correct dates** — `photoTakenTime` is UTC; the local time and `OffsetTimeOriginal`
  are derived from GPS, and videos get the correct `QuickTime:CreateDate`.
- **Robust matching** — handles Google's truncated `*.supplemental-metadata.json` names
  ([Issue #353](https://github.com/TheLastGimbus/GooglePhotosTakeoutHelper/issues/353)),
  `-edited`/`(N)` variants, and Live/Motion Photo siblings — by prefix, not magic numbers.
- **Atomic deduplication** — content-hash dedup that is race-free under full parallelism.
- **Album organization** — recreates albums via symlink → hardlink → copy fallback.
- **Long-path safe**, multi-archive aware, resumable, with a dry-run preview.
- **Bilingual UI** — Hebrew (RTL) and English (LTR), switchable live.

## How it compares

Other good tools exist; pick by what you need. Facts as of September 2026, from each project's README.

| | **This tool** | [GooglePhotosTakeoutHelper](https://github.com/TheLastGimbus/GooglePhotosTakeoutHelper) | [immich-go](https://github.com/simulot/immich-go) | [google-photos-exif](https://github.com/mattwilson1024/google-photos-exif) |
|:--|:--|:--|:--|:--|
| Purpose | Fix a Takeout into a clean local library | Same | Upload a Takeout into an [Immich](https://immich.app) server | Fill missing `DateTimeOriginal` |
| Platform | Windows (GUI wizard + CLI) | Windows / macOS / Linux (CLI) | Windows / macOS / Linux (CLI) | Any (Node CLI) |
| Reads the ZIPs directly | Yes, multi-part too | No — unzip and merge folders first | Yes | No — unzipped folder |
| Writes into the files | Date **+ timezone offset + GPS + description** (ExifTool) | Date only (GPS "missing in the Dart version"); suggests running ExifTool yourself afterwards | Not the goal — metadata goes to the server | `DateTimeOriginal` only |
| Timezone-correct local time | From GPS, with fallback zone | No | Server-side | No |
| Truncated `…supplemental-metad.json` names | Handled | Open issue [#353](https://github.com/TheLastGimbus/GooglePhotosTakeoutHelper/issues/353) | Handled | — |
| Albums | shortcut / duplicate / JSON manifest / none | Same options | Created on the server | — |
| Duplicates | Content-hash dedup | Yes | Server-side | — |
| Resumable, dry-run | Yes / Yes | — / — | Yes / Yes | — / — |
| Last release | see badge above | v3.4.3 (Sep 2023) | active | May 2024 |

If you run Immich, use immich-go. If you are on macOS/Linux, GPTH is the closest equivalent. If you want the metadata *inside* the files on Windows, with a wizard, this is the one.

## Quick start

<div align="center">

[![Download installer](https://img.shields.io/badge/%E2%AC%87%EF%B8%8F%20Download%20for%20Windows-Setup%20EXE-0D7377?style=for-the-badge&logo=windows)](https://github.com/itielbru/gphotos-takeout-organizer/releases/latest/download/GPhotosTakeout-Setup-win-x64.exe)

**Windows 10 / 11 · one click · no admin rights** · [![Latest version](https://img.shields.io/github/v/release/itielbru/gphotos-takeout-organizer?label=latest&color=0D7377)](https://github.com/itielbru/gphotos-takeout-organizer/releases/latest)

</div>

The button above downloads the installer directly. Run it, click through, done — it installs per-user (no admin rights needed), adds a Start Menu shortcut, includes the CLI **and a bundled ExifTool**, and registers a standard uninstaller. Everything works out of the box: add your Takeout ZIPs → pick options → run.

Prefer not to install anything? Both alternatives are on the [latest release](https://github.com/itielbru/gphotos-takeout-organizer/releases/latest) page:

| Alternative | File to grab | Notes |
|:--|:--|:--|
| Portable app (zip) | `GPhotosTakeout-App-<version>-win-x64.zip` | Extract, run `GPhotosTakeout.App.exe` inside. Same app, no shortcuts or uninstaller. |
| Command line (CLI) | `gptakeout-<version>-win-x64.exe` | Single self-contained file — see [Command line](#command-line-headless) below. |

> **SmartScreen note:** the executables are not code-signed, so on first run Windows
> SmartScreen may warn you. Click **More info → Run anyway** to continue. This is expected
> for unsigned open-source apps. Free code signing via [SignPath Foundation](https://signpath.org)
> was declined for now (the project needs broader public recognition first); we will reapply
> — see the [code signing policy](SECURITY.md#code-signing-policy).
>
> **Why the portable App is a zip and not a single .exe:** WinUI 3's `PublishSingleFile` mode for
> unpackaged apps crashes on startup ([microsoft/WindowsAppSDK#2597](https://github.com/microsoft/WindowsAppSDK/issues/2597))
> — a known, still-open upstream bug, not something we can fix in this repo. The CLI has no
> XAML/WindowsAppSDK dependency, so single-file publishing works fine for it. The installer
> sidesteps the issue entirely by installing the app folder for you.

### Command line (headless)

Download `gptakeout-<version>-win-x64.exe` from the [latest release](https://github.com/itielbru/gphotos-takeout-organizer/releases/latest) and run it directly:

```powershell
# Dry-run preview — plans and reports without writing anything
.\gptakeout-<version>-win-x64.exe -i takeout-001.zip -o C:\Out --dry-run --report plan.json

# Real run with a CSV report
.\gptakeout-<version>-win-x64.exe -i takeout-001.zip -i takeout-002.zip -o C:\Out --report report.csv

# Full help
.\gptakeout-<version>-win-x64.exe --help
```

Tip: rename it to `gptakeout.exe` (or put it on your `PATH`) to match the shorter `gptakeout …`
commands used throughout [docs/cli-cookbook.md](docs/cli-cookbook.md).

Building from source instead of downloading the release binary:

```powershell
dotnet run --project src/GPhotosTakeout.Cli -- --help
```

Key flags: `--structure yearmonth|albums|flat`, `--albums`, `--duplicates`,
`--timezone <IANA>`, `--no-metadata`, `--exiftool <path>`, `--dry-run`, `--report <.json|.csv>`,
`--log <path>`, `--no-log`, `-v`. Exit codes: `0` success · `1` completed with errors ·
`2` invalid input · `3` cancelled.

## ExifTool

Releases (installer and portable zip) bundle a pinned, checksum-verified
[ExifTool](https://exiftool.org) build in the `Tools\` folder next to the app, so metadata
writing works with no extra setup; the CLI finds it there too, or takes an explicit
`--exiftool <path>`. The in-app one-click installer (into `%LocalAppData%\GPhotosTakeout\Tools`)
remains for source builds and for updating ExifTool later. When building from source you can
also just place `exiftool.exe` (with its `exiftool_files/` folder) under `Tools/` next to the
executable. Without ExifTool the app still organizes and dates files, but won't write metadata
into them.

## Build from source

```powershell
# Tests (87)
dotnet test tests/GPhotosTakeout.Tests/GPhotosTakeout.Tests.csproj

# App (platform is required — x64 or ARM64)
dotnet build src/GPhotosTakeout.App/GPhotosTakeout.App.csproj -p:Platform=x64
```

Requires the **.NET 9 SDK**. See [CONTRIBUTING.md](CONTRIBUTING.md) for the full dev setup
(including restoring ExifTool locally) and [ARCHITECTURE.md](ARCHITECTURE.md) for the engine
design, concurrency model, and the matching/date/timezone strategy.

## Screenshots

The whole flow, start to finish — add the ZIPs, keep the defaults, run:

<p align="center"><img src="docs/assets/wizard.gif" alt="Wizard walkthrough: select ZIPs, options, run, summary" width="760"></p>

| English (LTR) | עברית (RTL) |
|:---:|:---:|
| ![English wizard](docs/assets/wizard-en.png) | ![Hebrew wizard](docs/assets/wizard-he.png) |

The UI is fully bilingual and switchable live — the whole layout mirrors for Hebrew.

## Issues & support

Bug reports and feature requests are read and taken seriously. If something doesn't work — wrong dates, missing files, a crash — please [open an issue](https://github.com/itielbru/gphotos-takeout-organizer/issues) with as much detail as you can: OS version, which Takeout export caused the problem, and the relevant lines from the log file (`%LocalAppData%\GPhotosTakeout\logs\`). Every report gets a response.

For security issues, please use [private vulnerability reporting](https://github.com/itielbru/gphotos-takeout-organizer/security/advisories/new) instead of a public issue.

## Output structures

```
YearMonth (default)            Albums                   Flat
─────────────────────────      ─────────────────────    ────────────────────
output/                        output/                  output/
└── ALL_PHOTOS/                ├── Summer Trip/         └── ALL_PHOTOS/
    ├── 2023/                  │   └── IMG_001.jpg          ├── IMG_001.jpg
    │   ├── 2023-07/           └── Family/                  └── IMG_002.jpg
    │   │   └── IMG_001.jpg        └── IMG_002.jpg
    │   └── 2023-08/
    │       └── IMG_002.jpg
    └── Undated/
        └── IMG_nodate.jpg
```

Special folders (Archive, Trash, Locked Folder) are always segregated into their own top-level subdirectory, regardless of output structure.

## Album strategy comparison

| Strategy | Disk space | Requires | Photo app support |
|----------|-----------|----------|-------------------|
| Shortcut (symlink → hardlink → copy) | None (unless copy) | Developer Mode for symlinks | Varies |
| Duplicate | 2× | — | Always works |
| JSON Manifest (`albums.json` at the output root) | None | Custom parser | Manual |
| Nothing | None | — | No album grouping |

`Shortcut` is the default: it tries a symlink first, falls back to a hardlink on the same drive, then copies. The fallback chain is fully automatic.

## Documentation

- [ROADMAP.md](ROADMAP.md) — the phased plan to a polished, finished product, with priorities and acceptance criteria.
- [ARCHITECTURE.md](ARCHITECTURE.md) — engine design, concurrency model, the #353 matching trick, date/timezone hierarchy.
- [CONTRIBUTING.md](CONTRIBUTING.md) — build, test, and contribution workflow.
- [SECURITY.md](SECURITY.md) — security policy (no telemetry; processes files locally).
- [docs/troubleshooting.md](docs/troubleshooting.md) — wrong dates, missing files, ExifTool issues, Live Photos, exit codes.
- [docs/cli-cookbook.md](docs/cli-cookbook.md) — CLI recipes: dry-run, automation scripts, report parsing, exit code handling.
- [docs/performance.md](docs/performance.md) — tuning `--cpu`, `--exif-parallel`, and advice for large datasets and NAS targets.
- [README.he.md](README.he.md) — Hebrew documentation.
- [DEVELOPMENT.md](DEVELOPMENT.md) — development journal (Hebrew).

## License

[MIT](LICENSE) © 2026 Itiel Bru.
