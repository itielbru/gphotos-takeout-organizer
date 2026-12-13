# Repo Stabilization and Backlog Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Land the in-flight PRs safely, fix the CI/ExifTool weakness that blocked #72, then work the open backlog in a deliberate order.

**Architecture:** Work in small independent PRs against `main`. Anything that changes `main`, closes a PR, or writes to GitHub on the owner's behalf waits for the owner's explicit yes. CI on the Windows runner is the only verification for .NET code (no .NET SDK in the cloud session).

**Tech Stack:** C# / .NET 9, WinUI 3 App, xUnit, ExifTool 13.59 (pinned in `src/GPhotosTakeout.App/Services/ExifToolInstaller.cs`), GitHub Actions (`ci.yml`, `release.yml`, `msix.yml`).

**Spec:** No separate spec. Inputs are the open PRs #69, #70, #72 (superseded by #73), issues #35, #36, #41, #71, and `ROADMAP.md`.

## Global Constraints

- Product stays Windows-only on .NET 9; no telemetry; MIT license (ROADMAP, PRODUCT.md).
- Line endings follow `.gitattributes` (`* text=auto eol=crlf`); edit files without converting their existing endings, so diffs stay minimal.
- ExifTool version and SHA-256 live only in `ExifToolInstaller.cs`; workflows parse them from there.
- Never skip or disable a test to get CI green.
- Merging, closing PRs/issues and commenting on GitHub need the owner's explicit approval each time.
- Credit external contributors: keep their commits in history.

## Review Focus

- ExifTool mirror (SourceForge/exiftool.org) unavailable during CI: `build-test` fails for a non-code reason; decide whether a retry or cache is needed (Task 1).
- Report/log path equal to an input ZIP via symlink or hardlink: the input must survive untouched (covered by #72's tests; re-confirm on Windows in Task 1).
- Two input ZIPs with the same file name, or repeated entries in one ZIP: resume keys must stay stable for ordinary exports (Task 1).
- Mixed Hebrew/Latin paths and RTL layout in the wizard (Task 5).
- ETA formatting edge cases when extracted from `MainViewModel`: zero, sub-second, over 24 hours (Task 4).

---

### Task 1: Land #73 (supersedes #72)

**Files:**
- Modify (already done on branch): `.github/workflows/ci.yml`, `tests/GPhotosTakeout.Tests/ExifToolIntegrationTests.cs`, `tests/GPhotosTakeout.Tests/GPhotosTakeout.Tests.csproj`

**Interfaces:**
- Produces: a green `main` containing the input-protection and per-file ExifTool failure reporting from #72.

- [ ] **Step 1: Read the CI result on #73** (`build-test`, `build-app`, `security`, CodeQL). Expected: `build-test` shows 199 passed.
- [ ] **Step 2: If `build-test` fails**, pull the job log and fix the root cause on the same branch. Do not re-run more than once.
- [ ] **Step 3: Confirm the ExifTool tests actually executed** in the log (`FailedWriteIsReportedPerFileAndWorkerProcessesNextFile` etc. reported Passed, not skipped).
- [ ] **Step 4: Owner decision:** mark #73 ready, merge, then close #72 with a short thank-you to the contributor naming #73.

### Task 2: Merge Dependabot PRs #69 and #70

**Files:** `.github/workflows/release.yml` (#69), `src/GPhotosTakeout.App/GPhotosTakeout.App.csproj` and `tests/GPhotosTakeout.Tests/GPhotosTakeout.Tests.csproj` (#70).

- [ ] **Step 1: Re-check both are green** against current `main` after Task 1 (they were `clean` and green on 2026-12-13).
- [ ] **Step 2: Owner approves**, merge #69 and #70 one at a time; wait for `main` CI after each.

### Task 3: Investigate the `MissingMethodException` seen in the test project

**Files:** read-only: `GPhotosTakeout.Tests.csproj`, `GPhotosTakeout.App.csproj`, `Directory.Build.props`.

**Interfaces:**
- Produces: a written conclusion on whether the App's in-app ExifTool download is also affected (it uses the same `HttpClient` code path).

- [ ] **Step 1: Add a temporary CI diagnostic** (separate branch): `dotnet list package --include-transitive` on the test and App projects, grep for `System.Diagnostics.DiagnosticSource`.
- [ ] **Step 2: Compare the resolved version** against the .NET 9 runtime's own; a mismatch is the likely cause (hypothesis, not yet confirmed).
- [ ] **Step 3: Decide:** pin the package in `Directory.Build.props`, or conclude it is test-project-only and note it in the PR. Remove the diagnostic.

### Task 4: #35 Extract pure logic from `MainViewModel`

**Files:**
- Create: `src/GPhotosTakeout.Core/` (or a WinUI-free location the test project can reference) helper class; exact name chosen in Step 1.
- Modify: `src/GPhotosTakeout.App/ViewModels/MainViewModel.cs`
- Test: `tests/GPhotosTakeout.Tests/` new test file, style of `OutputPathBuilderTests.cs`.

- [ ] **Step 1: List the pure helpers** in `MainViewModel.cs` (ETA formatting, ComboBox index to enum mapping, phase-name translation) and fix the class name and signatures in this plan before coding.
- [ ] **Step 2: Write failing tests** per helper, including ETA at 0 s, under 1 s, and over 24 h.
- [ ] **Step 3: Move the helpers** with no behavior change; `MainViewModel` calls the new class.
- [ ] **Step 4: CI green; update ROADMAP 3.1 checkbox.**

### Task 5: #36 Accessibility and RTL audit

**Files:** `src/GPhotosTakeout.App/MainWindow.xaml`.

- [ ] **Step 1: Owner (Windows, Narrator) records findings** as a comment on #36: keyboard-only flow, `AutomationProperties.Name` on controls, RTL mirroring, mixed Hebrew/Latin paths, high contrast.
- [ ] **Step 2: Turn each finding into one small PR** with the XAML fix; no audit item is fixed blind.

### Task 6: Documentation hygiene

**Files:** `ROADMAP.md`, `ROADMAP.he.md`, `CHANGELOG.md`.

- [ ] **Step 1: Verify the latest release tag** (tags go to v1.3.3) and update the "current release" line, which still says v1.1.0.
- [ ] **Step 2: Reconcile code signing:** ROADMAP says "no code signing for now"; #41 documents SignPath declining on 2026-09-22. State the reapply criteria in one place.
- [ ] **Step 3: Check coverage gate:** `ci.yml` already sets `MIN_LINE: 65`; read the latest measured coverage and update ROADMAP 2.6 accordingly, raising to 70 only if measured coverage allows.
- [ ] **Step 4: Mirror every change in the Hebrew file.**

### Task 7: Park the large items

- [ ] **#71 (Rust/Tauri rewrite):** split into sub-issues (core crate, CLI, Tauri shell, i18n/RTL spike) when the owner decides to start; no code until then.
- [ ] **#41 (code signing):** no action until the project has the external signals SignPath asked for.

---

**Self-review notes:** Spec coverage: every open PR and issue maps to a task. Task 4's file and class names are intentionally decided in its Step 1, because they depend on reading `MainViewModel.cs`, which this plan did not do. Task 3's cause is a hypothesis and is labeled as such.
