export type ThemeMode = "system" | "light" | "dark";

export type WizardStep = "source" | "options" | "run" | "summary";

export type OutputStructure = "YearMonth" | "Albums" | "Flat";
export type AlbumStrategy = "Shortcut" | "Duplicate" | "JsonManifest" | "Nothing";
export type DuplicateHandling = "KeepBest" | "KeepAll";

export interface SelectedZip {
  path: string;
  sizeBytes: number | null;
}

export interface ExpandedInputsResult {
  zips: SelectedZip[];
  rejectedCount: number;
}

export interface AppInfo {
  name: string;
  version: string;
  coreVersion: string;
  defaultTimeZone: string | null;
  defaultCpuParallelism: number;
  metadataEngineReady: boolean;
}

export interface ProcessingOptions {
  input_zips: string[];
  output_directory: string;
  output_structure: OutputStructure;
  album_strategy: AlbumStrategy;
  duplicate_handling: DuplicateHandling;
  fallback_time_zone: string | null;
  exiftool_path: string | null;
  write_metadata: boolean;
  use_exif_fallback: boolean;
  dry_run: boolean;
  cpu_parallelism: number;
  exiftool_parallelism: number;
  exiftool_timeout_secs: number;
}

export interface ProcessingProgressEvent {
  phase: string;
  total: number;
  processed: number;
  currentFile: string | null;
  errors: number;
  elapsedSeconds: number;
  itemsPerSecond: number;
  etaSeconds: number | null;
}

export interface FileOutcome {
  fileName: string;
  sourceFolder: string;
  matched: boolean;
  dateSource: string | null;
  destinationPath: string | null;
  metadataWritten: boolean;
  isDuplicate: boolean;
  planned: boolean;
  error: string | null;
}

export type ExportNotice =
  | { kind: "ok" }
  | { kind: "error"; message: string; action?: "open" };

export interface ProcessingReport {
  totalMedia: number;
  skippedNonMedia: number;
  alreadyDone: number;
  matched: number;
  unmatched: number;
  duplicates: number;
  metadataWritten: number;
  specialFolderItems: number;
  errors: number;
  cancelled: boolean;
  dryRun: boolean;
  errorMessages: string[];
  outcomes: FileOutcome[];
}

export interface PersistedPreferences {
  locale?: "en" | "he";
  outputStructure?: OutputStructure;
  albumStrategy?: AlbumStrategy;
  duplicateHandling?: DuplicateHandling;
  writeMetadata?: boolean;
  useExifFallback?: boolean;
  cpuParallelism?: number;
  exiftoolParallelism?: number;
}
