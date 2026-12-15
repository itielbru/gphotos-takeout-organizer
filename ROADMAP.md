# Roadmap

[English](ROADMAP.md) · [עברית](ROADMAP.he.md)

The path from the current release (v1.4.0 — the final C#/WinUI 3 feature release) and into the cross-platform Rust + Tauri 2 rewrite (#71, tracked under `v2/` via
#106–#110). For the 1.x line, the product stays **Windows-only**, and distribution stays
**GitHub Releases** (no Store for now). Releases are unsigned: SignPath Foundation declined
the application on 2026-09-22 and welcomes a reapplication once the project has broader
public recognition (tracked in #41). The winget submission (microsoft/winget-pkgs#438719)
passed automated validation and was closed manually on 2026-10-23 after waiting a month for
a moderator; the manifest stays in `installer/winget/` and is planned for resubmission after
v1.4.0.

Each item carries a priority (**P0** = correctness bug users can hit today,
**P1** = important gap, **P2** = polish) and an acceptance criterion. Checkboxes track
status; items link to the code they touch.

## Phase 1 — Core correctness (target: v1.2.0)

Closing the gap between what the docs promise and what the pipeline actually runs.

- [x] **1.1 Wire the file-modified-time date fallback** (P0)
  `DateResolver` supports a last-resort file-modified-time tier, but the pipeline always
  passes `fileModifiedUtc: null`, so the tier never fires. Capture
  `ZipArchiveEntry.LastWriteTime` during indexing and pass it through.
  *Accept:* a media file with no sidecar, no filename date, and no folder year is dated
  from its ZIP entry timestamp (`DateSource=FileModified`) and lands in the right
  year/month folder; covered by an integration test.

- [x] **1.2 Fix `--albums json` CLI parsing** (P0)
  The help text advertises `--albums json`, but the enum member is `JsonManifest`, so the
  documented value exits with a usage error. Accept `json` as an alias.
  *Accept:* `gptakeout --albums json` parses; unit test covers the alias.

- [x] **1.3 Fix the album-shortcut ordering race** (P0)
  An album link is created only when the album copy *loses* the dedup race. If the album
  copy is extracted first (becomes the hash owner), no `Albums/` entry is ever created.
  Materialize the album entry on every path: duplicate branch, owner branch, and KeepAll.
  *Accept:* with the album entry ordered first in the archive, the `Albums/<name>/<file>`
  entry still exists after the run; test asserts it unconditionally.

- [x] **1.4 Implement the `Duplicate` album strategy** (P1)
  `--albums duplicate` currently behaves like `nothing` — the album copy is deduped away
  and nothing is materialized. It should place a physical copy under `Albums/<name>/`.
  *Accept:* test asserts a real file (not a link) exists in the album folder.

- [x] **1.5 Implement the `JsonManifest` album strategy** (P1)
  Emit an `albums.json` manifest at the output root (schema v1: album name → files with
  paths relative to the output root, forward slashes).
  *Accept:* manifest exists after a run, schema validated in a test.

- [x] **1.6 Document `Nothing` semantics** (P2)
  Under KeepBest it is a proper no-op; under KeepAll album copies still land as physical
  extra copies in `ALL_PHOTOS`. Document, don't change.
  *Accept:* README/cookbook explain the KeepAll caveat.

- [x] **1.7 EXIF-read date fallback** (P1)
  The `DateSource.Exif` tier is implemented and tested but unreachable — the pipeline
  passes `exifDateLocal: null`. Read `DateTimeOriginal` (images) / `CreationDate` (video)
  with the managed MetadataExtractor library after extraction and re-resolve when the
  sidecar produced no date. Opt-out via `--no-exif-fallback`.
  *Accept:* a file with EXIF `DateTimeOriginal` but no sidecar gets `DateSource=Exif` and
  the matching year/month folder; dry-run limitation (no extraction → no EXIF read)
  documented in troubleshooting.

## Phase 2 — Tests & quality hardening (target: v1.2.x)

- [x] **2.1 Unit tests for the CLI parser** (P1)
  `CliOptions.Parse` and `ToProcessingOptions` are untested and duplicated against the
  help text. Add `InternalsVisibleTo` + a test-project reference to the CLI project.
  *Accept:* ~20 cases covering defaults, every flag, enum aliases, and error paths.

- [x] **2.2 Default fallback timezone from the system** (P1)
  `Asia/Jerusalem` is hardcoded as the app-wide default. Derive the default from the
  system timezone (converted to IANA), keeping `Asia/Jerusalem` only in examples.
  *Accept:* unit test that the resolved default is a valid IANA id.

- [x] **2.3 `TryDelete` logs failures** (P2)
  Temp-file cleanup failures are currently swallowed silently.
  *Accept:* a warning with the path is logged on failure.

- [x] **2.4 Remove the dead `ExportReport` command stub** (P2)
  The RelayCommand is never bound (the window uses `Click="OnExportReport"`); delete the
  stub and its dead `NotifyCanExecuteChanged` call.

- [x] **2.5 Single-source the version number** (P2)
  `Directory.Build.props` says 1.1.0 while `Package.appxmanifest` says 1.0.0.0 — already
  drifted. Sync the manifest and add a CI step to the MSIX workflow that rewrites the
  manifest version from `Directory.Build.props`.

- [x] **2.6 Raise the coverage gate 60 → 65 → 70** (P2)
  65 shipped with 2.1; 70 shipped after measuring 76.9% line coverage on `main`
  (CI cobertura report, 2026-12-13). The gate is `MIN_LINE` in `ci.yml`.

## Phase 3 — App polish (final 1.x feature release: v1.4.0)

After v1.4.0 ships, the C#/WinUI 3 App enters maintenance and bugfix-only mode while new UI
features are built natively in `v2/` (#71).

- [x] **3.1 ViewModel testability** (P1) — `ProgressText` (ETA + phase translation) and
  `OptionMapping` (index↔enum mapping) extracted to Core and unit-tested (#114).
- [ ] **3.2 Per-file results viewer** (P2) — moved to `v2/` (#109, part of #71).
- [ ] **3.3 Expose advanced options in the App** (P2) — moved to `v2/` (#109, part of #71).
- [ ] **3.4 Accessibility & RTL audit** (P2) — core fixes shipped in v1.3.5 (#84–#89) and
  App confirmed dark-only by design (#90, #102); final screen verification planned on the
  v1.4.0 draft build.
- [x] **3.5 Dropped folder ZIP scanning** (P1) — recursively scan folders dropped onto Step 1
  for ZIP archives (#104, #112).
- [x] **3.6 Windows App SDK picker unification** (P1) — migrated `FolderPicker` and
  `FileSavePicker` to `Microsoft.Windows.Storage.Pickers`, matching #99 (#105, #113).

## Phase 4 — Maintenance & finish line

- [ ] **4.1 Re-test single-file App publishing** on each new WindowsAppSDK release; the
  v1.1.0 startup crash is upstream
  ([microsoft/WindowsAppSDK#2597](https://github.com/microsoft/WindowsAppSDK/issues/2597)).
  Until fixed, the App ships as a zipped folder.
- [ ] **4.2 Refresh [docs/performance.md](docs/performance.md)** with measurements from a
  large real-world Takeout (100 GB+), including EXIF-fallback overhead.
- [ ] **4.3 Dependency & ExifTool policy** — document the update cadence for NuGet
  dependencies (dependabot already runs) and the pinned-ExifTool upgrade policy.
- [ ] **4.4 Ideas backlog** (explicitly out of scope for 1.x): unzipped-Takeout folder
  input, Motion Photo pairing (keep MP/MOV siblings together), partner-shared media
  segregation options, cross-platform CLI.
