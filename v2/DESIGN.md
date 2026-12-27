# DESIGN.md — GPhotos Takeout Organizer v2

> **Design System:** Vercel Geist × shadcn/ui (`New York / Vega` precision, crisp monochrome surfaces, 1px hairline structure, zero clutter)
> **Platforms:** Windows (WebView2) & macOS (WKWebView) via Tauri 2 + React 19 + Tailwind CSS v4
> **Locales:** English (`ltr`) & Hebrew (`rtl`) first-class, architected for Tier 1/Tier 2 expansion

---

## 1. Visual Philosophy & Product Direction

v2 is built fresh from first principles with all lessons learned from v1. It preserves every data-integrity guarantee of `gphotos-core` (verified against `tests/parity/`), while delivering a calm, high-craft consumer desktop experience inspired by **Vercel's Geist design language**:

- **Stark clarity over decoration:** High-contrast monochrome surfaces, crisp `1px` borders, subtle elevation, generous whitespace, and one blue accent for the selected, active and primary-action elements, and semantic colors for state (success, warning, destructive).
- **Approachable consumer flow:** 4 calm wizard steps (**Source → Options → Processing → Summary**). Default options fit 90% of libraries; power-user controls (`CPU/ExifTool parallelism`, `EXIF fallback`, `Resume`) live inside a collapsed native `<details>` disclosure.
- **Invisible ExifTool:** Metadata embedding is a silent built-in engine capability. Never show technical "ExifTool detected" banners or leave `*_original` files; surface only plain-language recovery guidance if an unexpected failure occurs.
- **One step, one screen:** At the default `960×700` window each step fits without scrolling (results scroll inside their table). The footer with the step's actions is sticky.
- **Responsive down to `440px`:** Every header, stepper, option grid, and results table adapts smoothly to narrow windows without horizontal clipping or mid-word breaks (fixing the v1 440-DIP stepper/wrapping issue).

---

## 2. Color Tokens (Vercel Geist — Light & Dark)

All UI surfaces, borders, text, and controls MUST consume semantic CSS custom properties from `src/index.css` (`color-scheme: light dark`, `light-dark()` with `@media (prefers-color-scheme: dark)` fallback). Never hardcode hex values inside components.

| Token | Light Mode (Geist White) | Dark Mode (Geist Obsidian) | Role |
| --- | --- | --- | --- |
| `--background` | `#ffffff` | `#0a0a0a` | App canvas |
| `--card` | `#ffffff` | `#0a0a0a` | Primary card surfaces |
| `--surface-subtle` | `#f4f4f5` | `#111111` | Recessed panels, dropzones, table headers, KPI tiles |
| `--surface-hover` | `#f0f0f2` | `#1a1a1a` | Interactive hover surface |
| `--border` | `#e0e0e3` | `#262626` | Hairline dividers & card borders (`1px`) |
| `--border-strong` | `#c4c4c9` | `#3a3a3a` | Emphasized inputs & hovered cards |
| `--foreground` | `#0a0a0a` | `#ededed` | Primary headings & body copy |
| `--muted-foreground` | `#4d4d52` | `#b8b8bd` | Secondary labels & helper text (WCAG AA ≥ 4.5:1) |
| `--primary` | `#0a5bd3` | `#5aa2ff` | Primary buttons, active step, selected option ring |
| `--primary-foreground` | `#ffffff` | `#04101f` | Text/icons on `--primary` |
| `--secondary` | `#ffffff` | `#141414` | Secondary outlined buttons |
| `--secondary-foreground` | `#0a0a0a` | `#ededed` | Text/icons on `--secondary` |
| `--focus-ring` | `#0070f3` | `#3291ff` | Keyboard `:focus-visible` outline (`2px` + `2px` offset) |
| `--success` | `#0b7a3e` | `#46a758` | Completed badges, restored-date metrics |
| `--success-soft` | `rgba(11, 122, 62, 0.10)` | `rgba(70, 167, 88, 0.15)` | Success pill surface |
| `--warning` | `#a15c07` | `#f5a623` | Duplicate badges & notices |
| `--warning-soft` | `rgba(161, 92, 7, 0.10)` | `rgba(245, 166, 35, 0.15)` | Warning pill surface |
| `--destructive` | `#cb2431` | `#ff4d4f` | Error badges, remove/cancel destructive actions |
| `--destructive-soft` | `rgba(203, 36, 49, 0.10)` | `rgba(255, 77, 79, 0.15)` | Error banner/pill surface |

---

## 3. Typography & Hierarchy

- **Sans stack:** `"Geist Variable", "Noto Sans Hebrew Variable", system-ui, -apple-system, sans-serif` (both bundled with the app via `@fontsource-variable`, so every machine renders the same)
- **Monospace stack (paths, filenames, counters):** `"Geist Mono Variable", "Noto Sans Hebrew Variable", ui-monospace, Consolas, monospace` (bundled)
- **Scale:**
  - App title (`<h1>`): `0.875rem` (`14px`), in the slim top bar, weight `600`, tracking `-0.025em`
  - Step title (`<h2>`): `1.1875rem` (`19px`), weight `600`, tracking `-0.02em`
  - Section/Group label (`<h3>`): `0.8125rem` (`13px`), weight `500`, `--muted-foreground`
  - Body / controls: `0.9375rem` (`15px`), line-height `1.5`
  - Captions / metadata / table cells: `0.8125rem` (`13px`), never smaller than `13px`
- **Numbers:** Always use `font-variant-numeric: tabular-nums` on counts, sizes, percentages, speed, and ETA so live updates never jitter.
- **Mixed-direction paths/filenames:** Every filesystem path and filename MUST render inside `<span dir="ltr" className="bidi-path">` (`unicode-bidi: isolate`) so Hebrew RTL layout never scrambles slashes, parentheses, or extensions.

---

## 4. Spacing, Geometry & Elevation

- **Container:** Centered `max-w-4xl` (`896px`), responsive horizontal padding (`16px` narrow → `24px` wide).
- **Radii:**
  - Cards & containers: `10px` (`--radius-card`)
  - Buttons, inputs, option cards: `8px` (`--radius-control`)
  - Badges & progress tracks: `9999px` (`--radius-pill`)
- **Borders & Shadows:** `1px solid var(--border)` is the primary hierarchy mechanism (Vercel signature). Cards use a soft shadow in light mode (`--shadow-card`), `none` in dark mode.
- **Targets:** Every clickable button/control has `min-block-size: 36px` (well above WCAG 2.5.8 `24×24px`).

---

## 5. Layout, RTL & Accessibility Rules (Do's & Don'ts)

- **No step panel:** each step sits directly on the window and fills its height; the action bar is at the bottom edge with a full-width divider.
- **One grid:** every setting is a row of `src/components/ui/layout.ts` (a `10rem` label column and a content column, `24px` apart), with spacing on a 4px scale.
- **Title bar:** the desktop window has no native title bar. The window never scrolls: only the step area under the step bar does. The app header is a drag region with the app name centred (below 600px it sits between the buttons) and settings on the physical left. Windows gets its own minimize / maximize / close in the physical top-right corner, macOS keeps the native traffic lights (overlay). Window settings live in `tauri.windows.conf.json` / `tauri.macos.conf.json`, which replace the whole `windows` array, so keep sizes in step with `tauri.conf.json`.
- **Top bar:** app name, steps and a gear button that holds language and theme; the steps take their own row when they do not fit.
- **Framed content:** the step bar sits in one frame; text in chips, segments and number tiles is centred in its frame.
- **Single choices:** a labelled row with a segmented control of native radios; only the selected option is explained underneath.

### Do
- Directional icons (the start button's play triangle) mirror in Hebrew (`rtl:-scale-x-100`).
- Use **CSS logical properties** (`padding-inline`, `margin-inline`, `text-start`, `border-inline-start`, `inset-inline-start`) so English LTR and Hebrew RTL mirror automatically.
- Keep **all user-visible copy** in `src/locales/en.json` and `src/locales/he.json` (zero hardcoded UI text).
- Update `document.title` when changing step or language (`<Step> | <App Name>`).
- Use native semantic HTML: `<header>`, `<nav aria-label="...">`, `<main>`, `<details>/<summary>` for collapsible Advanced Options, `<table>` with `<caption>` and `<th scope="col">` for results, `aria-live="polite"` for live progress announcements.
- Keep `prefers-reduced-motion: reduce` honoring instant transitions.
- Support full keyboard navigation and visible `:focus-visible` rings (`outline: 2px solid var(--focus-ring); outline-offset: 2px`).

### Don't
- **Never** add decorative gradients, glassmorphism blur, neon glows, or visual noise that contradicts Vercel's calm monochrome restraint.
- **Never** hardcode `left`/`right` margins, paddings, or text alignment for flow layout.
- **Never** put headings (`<h2>`/`<h3>`) inside `<summary>` (breaks screen reader button semantics).
- **Never** expose "ExifTool" technical jargon in normal UI states.
- **Never** allow the stepper or header to clip horizontally at `440px` width — use a responsive 2×2 / 4-column grid.
- **Never** render tens of thousands of DOM rows directly — virtualize the per-file results table with `@tanstack/react-virtual` and switch to stacked cards via `@container` queries when narrow.
