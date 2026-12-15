import type { PersistedPreferences, ThemeMode } from "./types";

const THEME_KEY = "color-scheme";
const PREFS_KEY = "gphotos-v2-prefs";

export function readStoredTheme(): ThemeMode {
  try {
    const raw = localStorage.getItem(THEME_KEY);
    if (raw === "light" || raw === "dark") return raw;
  } catch {
    // Ignore restricted storage environments.
  }
  return "system";
}

export function applyAndPersistTheme(theme: ThemeMode): void {
  const meta = document.querySelector('meta[name="color-scheme"]');
  const content = theme === "system" ? "light dark" : theme;
  if (meta) {
    meta.setAttribute("content", content);
  }
  document.documentElement.dataset.theme = theme;

  try {
    if (theme === "system") {
      localStorage.removeItem(THEME_KEY);
    } else {
      localStorage.setItem(THEME_KEY, theme);
    }
  } catch {
    // Theme still applies in-memory even if persistence is blocked.
  }
}

export function readStoredPreferences(): PersistedPreferences {
  try {
    const raw = localStorage.getItem(PREFS_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (parsed && typeof parsed === "object") {
      return parsed as PersistedPreferences;
    }
  } catch {
    // Ignore corrupted or unavailable storage.
  }
  return {};
}

export function saveStoredPreferences(prefs: PersistedPreferences): void {
  try {
    localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
  } catch {
    // Ignore restricted storage.
  }
}
