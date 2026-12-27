import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import type {
  AppInfo,
  ExpandedInputsResult,
  FileOutcome,
  ProcessingOptions,
  ProcessingProgressEvent,
  ProcessingReport,
} from "./types";

export type DragEventState = "enter" | "leave" | "drop";

export interface DragCallbacks {
  onEnter: () => void;
  onLeave: () => void;
  onDrop: (paths: string[]) => void;
}

export function runningInDesktop(): boolean {
  try {
    return isTauri();
  } catch {
    return false;
  }
}

/** Which window chrome the app has to draw around itself, if any. */
export function desktopPlatform(): "windows" | "macos" | null {
  if (!runningInDesktop()) return null;
  if (navigator.userAgent.includes("Windows")) return "windows";
  if (navigator.userAgent.includes("Mac")) return "macos";
  return null;
}

export async function fetchAppInfo(): Promise<AppInfo> {
  if (runningInDesktop()) {
    return invoke<AppInfo>("app_info");
  }
  return {
    name: "GPhotos Takeout Organizer",
    version: "2.0.0-alpha.0",
    coreVersion: "2.0.0-alpha.0",
    defaultTimeZone: Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC",
    defaultCpuParallelism: Math.max(1, Math.min(8, navigator.hardwareConcurrency || 4)),
    metadataEngineReady: true,
  };
}

export async function pickZipFiles(title: string): Promise<string[]> {
  if (!runningInDesktop()) {
    return [
      "takeout-20261215T0800-001.zip",
      "takeout-20261215T0800-002.zip",
    ];
  }
  const selected = await open({
    title,
    multiple: true,
    directory: false,
    filters: [{ name: "ZIP Archives", extensions: ["zip"] }],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickInputFolders(title: string): Promise<string[]> {
  if (!runningInDesktop()) {
    return ["Takeout_2025/takeout-20251201-001.zip"];
  }
  const selected = await open({
    title,
    multiple: true,
    directory: true,
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickOutputDirectory(title: string): Promise<string | null> {
  if (!runningInDesktop()) {
    return "C:\\Users\\Pictures\\Google Photos Organized";
  }
  const selected = await open({
    title,
    multiple: false,
    directory: true,
  });
  if (!selected || Array.isArray(selected)) return null;
  return selected;
}

export async function expandInputPaths(paths: string[]): Promise<ExpandedInputsResult> {
  if (runningInDesktop()) {
    return invoke<ExpandedInputsResult>("expand_inputs", { paths });
  }
  const zips = paths
    .filter((p) => p.toLowerCase().endsWith(".zip"))
    .map((path, i) => ({ path, sizeBytes: (1_450 + i * 320) * 1024 * 1024 }));
  return { zips, rejectedCount: paths.length - zips.length };
}

export async function subscribeNativeDragDrop(callbacks: DragCallbacks): Promise<UnlistenFn> {
  if (!runningInDesktop()) {
    return () => {};
  }
  return getCurrentWebview().onDragDropEvent((event) => {
    const payload = event.payload;
    if (payload.type === "enter" || payload.type === "over") {
      callbacks.onEnter();
    } else if (payload.type === "drop") {
      callbacks.onLeave();
      if (payload.paths.length > 0) {
        callbacks.onDrop(payload.paths);
      }
    } else {
      callbacks.onLeave();
    }
  });
}

let browserPreviewCancelled = false;

export async function runProcessing(
  options: ProcessingOptions,
  onProgress: (p: ProcessingProgressEvent) => void,
): Promise<ProcessingReport> {
  if (runningInDesktop()) {
    const unlisten = await listen<ProcessingProgressEvent>("processing-progress", (event) => {
      onProgress(event.payload);
    });
    try {
      return await invoke<ProcessingReport>("start_processing", { options });
    } finally {
      unlisten();
    }
  }

  // Deterministic preview simulation when running in browser dev mode (outside Tauri)
  browserPreviewCancelled = false;
  const sampleOutcomes = buildPreviewOutcomes(options.dry_run);
  const total = sampleOutcomes.length;
  for (let i = 0; i < total; i += 1) {
    if (browserPreviewCancelled) {
      return buildPreviewReport(sampleOutcomes.slice(0, i), true, options.dry_run);
    }
    const item = sampleOutcomes[i];
    if (!item) continue;
    onProgress({
      phase: i === 0 ? "Indexing" : i < 2 ? "Matching" : "Processing",
      total,
      processed: i + 1,
      currentFile: item.fileName,
      errors: item.error ? 1 : 0,
      elapsedSeconds: (i + 1) * 0.12,
      itemsPerSecond: 140,
      etaSeconds: Math.max(0, (total - i - 1) * 0.12),
    });
    await new Promise((resolve) => setTimeout(resolve, 65));
  }
  return buildPreviewReport(sampleOutcomes, false, options.dry_run);
}

export async function cancelProcessing(): Promise<void> {
  if (runningInDesktop()) {
    await invoke<boolean>("cancel_processing");
    return;
  }
  browserPreviewCancelled = true;
}

export async function openOutputDirectory(directory: string): Promise<void> {
  if (runningInDesktop()) {
    await openPath(directory);
  }
}

export async function exportReportFile(
  format: "csv" | "json",
  inputZips: string[],
  report: ProcessingReport,
  dialogTitle: string,
): Promise<string | null> {
  const defaultName = format === "csv" ? "takeout-report.csv" : "takeout-report.json";
  if (runningInDesktop()) {
    const target = await save({
      title: dialogTitle,
      defaultPath: defaultName,
      filters: [{ name: format.toUpperCase(), extensions: [format] }],
    });
    if (!target) return null;
    await invoke("export_report", {
      path: target,
      format,
      inputZips,
    });
    return target;
  }

  // Browser preview download fallback
  const content =
    format === "json"
      ? JSON.stringify(report, null, 2)
      : [
          "fileName,sourceFolder,matched,dateSource,destinationPath,metadataWritten,isDuplicate,error",
          ...report.outcomes.map((o) =>
            [
              o.fileName,
              o.sourceFolder,
              String(o.matched),
              o.dateSource ?? "",
              o.destinationPath ?? "",
              String(o.metadataWritten),
              String(o.isDuplicate),
              o.error ?? "",
            ]
              .map((v) => `"${v.replaceAll('"', '""')}"`)
              .join(","),
          ),
        ].join("\n");
  const blob = new Blob([content], { type: format === "json" ? "application/json" : "text/csv" });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = defaultName;
  anchor.click();
  URL.revokeObjectURL(url);
  return defaultName;
}

function buildPreviewOutcomes(dryRun: boolean): FileOutcome[] {
  return [
    {
      fileName: "טיול_אילת_2024.jpg",
      sourceFolder: "Photos from 2024",
      matched: true,
      dateSource: "Json",
      destinationPath: "2024/07/טיול_אילת_2024.jpg",
      metadataWritten: !dryRun,
      isDuplicate: false,
      planned: dryRun,
      error: null,
    },
    {
      fileName: "IMG_20231105_182210.heic",
      sourceFolder: "Photos from 2023",
      matched: true,
      dateSource: "Json",
      destinationPath: "2023/11/IMG_20231105_182210.heic",
      metadataWritten: !dryRun,
      isDuplicate: false,
      planned: dryRun,
      error: null,
    },
    {
      fileName: "יום_הולדת_דניאל.mp4",
      sourceFolder: "משפחה",
      matched: true,
      dateSource: "Json",
      destinationPath: "2024/03/יום_הולדת_דניאל.mp4",
      metadataWritten: !dryRun,
      isDuplicate: false,
      planned: dryRun,
      error: null,
    },
    {
      fileName: "PXL_20220814_091102.jpg",
      sourceFolder: "Photos from 2022",
      matched: false,
      dateSource: "Exif",
      destinationPath: "2022/08/PXL_20220814_091102.jpg",
      metadataWritten: false,
      isDuplicate: false,
      planned: dryRun,
      error: null,
    },
    {
      fileName: "IMG_20231105_182210(1).heic",
      sourceFolder: "Photos from 2023",
      matched: true,
      dateSource: "Json",
      destinationPath: null,
      metadataWritten: false,
      isDuplicate: true,
      planned: dryRun,
      error: null,
    },
    {
      fileName: "VID_20210402_broken.mp4",
      sourceFolder: "Photos from 2021",
      matched: false,
      dateSource: "Filename",
      destinationPath: null,
      metadataWritten: false,
      isDuplicate: false,
      planned: false,
      error: "Unexpected end of compressed archive stream",
    },
  ];
}

function buildPreviewReport(
  outcomes: FileOutcome[],
  cancelled: boolean,
  dryRun: boolean,
): ProcessingReport {
  const errors = outcomes.filter((o) => o.error !== null);
  return {
    totalMedia: outcomes.length,
    skippedNonMedia: 2,
    matched: outcomes.filter((o) => o.matched).length,
    unmatched: outcomes.filter((o) => !o.matched).length,
    duplicates: outcomes.filter((o) => o.isDuplicate).length,
    metadataWritten: outcomes.filter((o) => o.metadataWritten).length,
    specialFolderItems: 0,
    errors: errors.length,
    cancelled,
    dryRun,
    errorMessages: errors.map((e) => `${e.fileName}: ${e.error ?? ""}`),
    outcomes,
  };
}
