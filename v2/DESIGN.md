# v2 Design System & Product Direction

Source of truth for the **GPhotos Takeout Organizer v2** desktop UI (`Rust + Tauri 2 + React`, tracked in `#71`, `#108`, `#109`).

## Product Goal: Upgrade Every Aspect

v2 is not a literal 1:1 port of the WinUI 3 app. We preserve data-integrity guarantees and proven domain behavior (verified by `tests/parity/`), while upgrading the product across every dimension:

- **Visual craft & UX:** Clean, approachable consumer UI (not a cluttered technical dashboard) with a Vercel Geist visual reference built on semantic shadcn/ui (Base UI) tokens.
- **Themes:** Full **Light / Dark / System** theme support from day one (unlike v1's dark-only constraint), meeting WCAG AA contrast in every state.
- **True Internationalization & RTL:** First-class English (LTR) and Hebrew (RTL) for preview, architected for Tier 1/Tier 2 locales via bundled JSON resources (`i18next`), CSS logical properties (`margin-inline`, `padding-inline`, `text-start`), mixed-direction Unicode filename isolation, and Geist + Noto/system script fallbacks.
- **New capabilities built natively:**
  - **Per-file results viewer (ROADMAP 3.2):** Virtualized summary table filterable by error, duplicate, and date source alongside CSV/JSON export.
  - **Collapsible advanced options (ROADMAP 3.3):** CPU/ExifTool parallelism and EXIF-fallback controls tucked behind an expandable section so non-technical users stay uncluttered.
  - **Cross-platform:** Windows (WebView2) and macOS (WKWebView) with native file/folder dialogs, keyboard shortcuts, and reduced-motion support.

## Core Rules

1. **Semantic tokens only:** Colors, typography, spacing, radii, elevation, focus rings, and motion live in centralized CSS custom properties (`src/index.css`). Avoid hardcoded colors or bespoke duplicate controls.
2. **Logical CSS properties only:** Never use physical `left`/`right` margins, paddings, or borders for layout flow; use logical `inline-start`/`inline-end` so RTL mirroring is automatic.
3. **No hardcoded UI strings:** Every user-visible string, aria-label, and formatted error message comes from `src/locales/*.json`. Machine-readable report schemas and Rust error/event codes remain locale-independent.
4. **Accessible by default:** Visible focus rings, full keyboard navigation, `prefers-reduced-motion` compliance, high-DPI clarity, and automated `axe-core` + visual regression checks on both WebView2 and WKWebView before broad rollout.
5. **No preserving old compromises:** Known UX/engine limitations from v1 are fixed deliberately rather than replicated.
6. **Invisible ExifTool:** Metadata writing is treated as a built-in engine capability, never exposed as technical jargon. ExifTool ships bundled inside the app/release, runs silently in the background (`CREATE_NO_WINDOW`, `-overwrite_original`, UTF-8 filenames/captions), leaves no `*_original` files, and shows no technical "ExifTool detected" banner — surfacing only a plain-language recovery message if a rare failure occurs.
