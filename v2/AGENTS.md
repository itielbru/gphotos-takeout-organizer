# v2 Engineering & Agent Rules

Development rules for `v2/` (Rust + Tauri 2 + React, tracked in `#71` and sub-issues `#106`–`#110`).

## Architecture Boundaries

- **`v2/crates/core` (`gphotos-core`):** Pure, platform-independent processing engine (ZIP streaming, cross-archive sidecar matching, date/timezone resolution, SHA-256 deduplication, atomic placement, albums, resume, dry-run, reporting, ExifTool pool). Must have zero UI or Tauri dependencies.
- **`v2/crates/cli` (`gphotos-cli`):** Thin Clap CLI wrapper over `gphotos-core`.
- **`v2/apps/desktop/src-tauri` (`gphotos-desktop`):** Thin Tauri 2 IPC adapter with least-privilege capabilities. All filesystem work, archive reading, and validation live in Rust.
- **`v2/apps/desktop` (React + TypeScript + Vite):** Presentation, localization (`react-i18next`), accessibility, and state management only.

## Verification & Quality Gates

- **Rust (required in `.github/workflows/v2-ci.yml` on Windows + macOS):**
  - `cargo fmt --all -- --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace`
  - Target `>= 80%` line coverage on `gphotos-core` plus shared golden parity verification against `tests/parity/`.
- **Frontend (run locally via `npm` and in CI):**
  - `npm run typecheck` (strict TypeScript)
  - `npm run lint` (ESLint)
  - `npm test` (Vitest + React Testing Library)
  - `npm run build` (Vite production build)
- **Supply-chain & CI:**
  - All GitHub Actions in `.github/workflows/v2-ci.yml` must be pinned to full 40-character commit SHAs.
  - `.github/workflows/v2-ci.yml` triggers only on `v2/**`, `tests/parity/**`, or workflow changes so C# PRs stay isolated.
  - Never merge to `main` or weaken tests to pass CI.
