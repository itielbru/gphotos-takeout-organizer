import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

export function cn(...inputs: ClassValue[]): string {
  return twMerge(clsx(inputs));
}

export function formatBytes(bytes: number | null | undefined, locale: string): string {
  if (bytes == null || !Number.isFinite(bytes) || bytes < 0) {
    return "—";
  }
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const idx = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const value = bytes / 1024 ** idx;
  const formatted = new Intl.NumberFormat(locale, {
    maximumFractionDigits: idx >= 2 ? 2 : 0,
  }).format(value);
  return `${formatted} ${units[idx]}`;
}

export function formatDuration(seconds: number | null | undefined, locale: string): string {
  if (seconds == null || !Number.isFinite(seconds) || seconds < 0) {
    return "—";
  }
  const rounded = Math.max(1, Math.round(seconds));
  const mins = Math.floor(rounded / 60);
  const secs = rounded % 60;
  const nf = new Intl.NumberFormat(locale);
  if (mins === 0) {
    return locale.startsWith("he") ? `${nf.format(secs)} שנ׳` : `${nf.format(secs)}s`;
  }
  const hours = Math.floor(mins / 60);
  const remMins = mins % 60;
  if (hours === 0) {
    return locale.startsWith("he")
      ? `${nf.format(mins)} דק׳ ${nf.format(secs)} שנ׳`
      : `${nf.format(mins)}m ${nf.format(secs)}s`;
  }
  return locale.startsWith("he")
    ? `${nf.format(hours)} שע׳ ${nf.format(remMins)} דק׳`
    : `${nf.format(hours)}h ${nf.format(remMins)}m`;
}

export function displayBaseName(filePath: string): string {
  const parts = filePath.split(/[/\\]/).filter(Boolean);
  return parts[parts.length - 1] ?? filePath;
}
