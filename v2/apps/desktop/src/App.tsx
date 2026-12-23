import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { Globe, Images, Monitor, Moon, Sun } from "lucide-react";
import { useTranslation } from "react-i18next";
import { directionFor, type SupportedLocale } from "./i18n";
import { Stepper } from "./components/Stepper";
import { Badge } from "./components/ui/badge";
import { OptionsStep } from "./components/steps/OptionsStep";
import { RunStep } from "./components/steps/RunStep";
import { SourceStep } from "./components/steps/SourceStep";
import { SummaryStep } from "./components/steps/SummaryStep";
import {
  cancelProcessing,
  expandInputPaths,
  exportReportFile,
  fetchAppInfo,
  openOutputDirectory,
  pickInputFolders,
  pickOutputDirectory,
  pickZipFiles,
  runProcessing,
  runningInDesktop,
  subscribeNativeDragDrop,
} from "./lib/bridge";
import {
  applyAndPersistTheme,
  readStoredPreferences,
  readStoredTheme,
  saveStoredPreferences,
} from "./lib/storage";
import type {
  AlbumStrategy,
  AppInfo,
  DuplicateHandling,
  OutputStructure,
  ProcessingOptions,
  ProcessingProgressEvent,
  ProcessingReport,
  SelectedZip,
  ThemeMode,
  WizardStep,
} from "./lib/types";

export function App() {
  const { t, i18n } = useTranslation();
  const langSelectId = useId();
  const themeSelectId = useId();

  const initialPrefs = useMemo(() => readStoredPreferences(), []);
  const [theme, setTheme] = useState<ThemeMode>(() => readStoredTheme());
  const [step, setStep] = useState<WizardStep>("source");
  const [maxReachedIndex, setMaxReachedIndex] = useState(0);
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);

  // Source step state
  const [zips, setZips] = useState<SelectedZip[]>([]);
  const [outputDir, setOutputDir] = useState("");
  const [isDragActive, setIsDragActive] = useState(false);
  const [ignoredCount, setIgnoredCount] = useState(0);

  // Options step state
  const [outputStructure, setOutputStructure] = useState<OutputStructure>(
    initialPrefs.outputStructure ?? "YearMonth",
  );
  const [duplicateHandling, setDuplicateHandling] = useState<DuplicateHandling>(
    initialPrefs.duplicateHandling ?? "KeepBest",
  );
  const [albumStrategy, setAlbumStrategy] = useState<AlbumStrategy>(
    initialPrefs.albumStrategy ?? "Shortcut",
  );
  const [dryRun, setDryRun] = useState(false);
  const [writeMetadata, setWriteMetadata] = useState(initialPrefs.writeMetadata ?? true);
  const [useExifFallback, setUseExifFallback] = useState(initialPrefs.useExifFallback ?? true);
  const [cpuParallelism, setCpuParallelism] = useState(initialPrefs.cpuParallelism ?? 4);
  const [exiftoolParallelism, setExiftoolParallelism] = useState(
    initialPrefs.exiftoolParallelism ?? 2,
  );
  const [fallbackTimeZone, setFallbackTimeZone] = useState("");

  // Run & Summary state
  const [isRunning, setIsRunning] = useState(false);
  const [cancelling, setCancelling] = useState(false);
  const [progress, setProgress] = useState<ProcessingProgressEvent | null>(null);
  const [runError, setRunError] = useState<string | null>(null);
  const [report, setReport] = useState<ProcessingReport | null>(null);
  const [exportNotice, setExportNotice] = useState<{ kind: "ok" } | { kind: "error"; message: string } | null>(
    null,
  );

  const locale: SupportedLocale = i18n.language.startsWith("he") ? "he" : "en";
  const dir = directionFor(locale);
  const inDesktop = useMemo(() => runningInDesktop(), []);

  // Load initial app info from Tauri / preview
  useEffect(() => {
    let mounted = true;
    void fetchAppInfo().then((info) => {
      if (!mounted) return;
      setAppInfo(info);
      setFallbackTimeZone((prev) => prev || info.defaultTimeZone || "UTC");
      if (initialPrefs.cpuParallelism == null) {
        setCpuParallelism(info.defaultCpuParallelism);
      }
    });
    return () => {
      mounted = false;
    };
  }, [initialPrefs.cpuParallelism]);

  // Restore persisted locale once if stored
  useEffect(() => {
    if (initialPrefs.locale && initialPrefs.locale !== i18n.language) {
      void i18n.changeLanguage(initialPrefs.locale);
    }
  }, [initialPrefs.locale, i18n]);

  // Sync HTML lang, dir, and step-specific <title>
  useEffect(() => {
    document.documentElement.lang = locale;
    document.documentElement.dir = dir;
    document.title = `${t(`steps.${step}`)} | ${t("app.title")}`;
  }, [locale, dir, step, t]);

  // A new step starts at the top, with focus on its content (not on the first load)
  const mainRef = useRef<HTMLElement>(null);
  const shownStep = useRef(step);
  useEffect(() => {
    if (shownStep.current === step) return;
    shownStep.current = step;
    document.documentElement.scrollTop = 0;
    mainRef.current?.focus({ preventScroll: true });
  }, [step]);

  // Sync theme with <meta name="color-scheme">, dataset, and cross-tab storage events
  useEffect(() => {
    applyAndPersistTheme(theme);
  }, [theme]);

  useEffect(() => {
    const onStorage = (e: StorageEvent) => {
      if (e.key === "color-scheme") {
        setTheme(readStoredTheme());
      }
    };
    window.addEventListener("storage", onStorage);
    return () => window.removeEventListener("storage", onStorage);
  }, []);

  // Persist user preferences when adjusted
  useEffect(() => {
    saveStoredPreferences({
      locale,
      outputStructure,
      albumStrategy,
      duplicateHandling,
      writeMetadata,
      useExifFallback,
      cpuParallelism,
      exiftoolParallelism,
    });
  }, [
    locale,
    outputStructure,
    albumStrategy,
    duplicateHandling,
    writeMetadata,
    useExifFallback,
    cpuParallelism,
    exiftoolParallelism,
  ]);

  const mergeExpandedPaths = useCallback(async (paths: string[]) => {
    if (paths.length === 0) return;
    const expanded = await expandInputPaths(paths);
    setIgnoredCount(expanded.rejectedCount);
    if (expanded.zips.length === 0) return;

    setZips((prev) => {
      const seen = new Set(prev.map((z) => z.path.toLowerCase()));
      const next = [...prev];
      for (const item of expanded.zips) {
        const key = item.path.toLowerCase();
        if (!seen.has(key)) {
          seen.add(key);
          next.push(item);
        }
      }
      return next;
    });
  }, []);

  // Native Tauri drag-and-drop listener
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void subscribeNativeDragDrop({
      onEnter: () => setIsDragActive(true),
      onLeave: () => setIsDragActive(false),
      onDrop: (paths) => {
        if (!isRunning) {
          void mergeExpandedPaths(paths);
        }
      },
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, [isRunning, mergeExpandedPaths]);

  const handleChooseZips = async () => {
    const picked = await pickZipFiles(t("source.chooseZips"));
    await mergeExpandedPaths(picked);
  };

  const handleChooseFolder = async () => {
    const picked = await pickInputFolders(t("source.chooseFolder"));
    await mergeExpandedPaths(picked);
  };

  const handleChooseOutputDir = async () => {
    const dirPath = await pickOutputDirectory(t("source.outputLabel"));
    if (dirPath) setOutputDir(dirPath);
  };

  const handleStart = async () => {
    const options: ProcessingOptions = {
      input_zips: zips.map((z) => z.path),
      output_directory: outputDir.trim(),
      output_structure: outputStructure,
      album_strategy: albumStrategy,
      duplicate_handling: duplicateHandling,
      fallback_time_zone: fallbackTimeZone.trim() || null,
      exiftool_path: null,
      write_metadata: writeMetadata,
      use_exif_fallback: useExifFallback,
      dry_run: dryRun,
      cpu_parallelism: cpuParallelism,
      exiftool_parallelism: exiftoolParallelism,
      exiftool_timeout_secs: 300,
    };

    setRunError(null);
    setExportNotice(null);
    setProgress(null);
    setCancelling(false);
    setIsRunning(true);
    setStep("run");
    setMaxReachedIndex(2);

    try {
      const result = await runProcessing(options, (p) => setProgress(p));
      setReport(result);
      setStep("summary");
      setMaxReachedIndex(3);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setRunError(msg);
    } finally {
      setIsRunning(false);
      setCancelling(false);
    }
  };

  const handleCancel = async () => {
    setCancelling(true);
    await cancelProcessing();
  };

  const handleExport = async (format: "csv" | "json") => {
    if (!report) return;
    setExportNotice(null);
    try {
      const saved = await exportReportFile(
        format,
        zips.map((z) => z.path),
        report,
        format === "csv" ? t("summary.exportCsv") : t("summary.exportJson"),
      );
      if (saved) {
        setExportNotice({ kind: "ok" });
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setExportNotice({ kind: "error", message: msg });
    }
  };

  const ThemeIcon = theme === "light" ? Sun : theme === "dark" ? Moon : Monitor;

  return (
    <div dir={dir} className="min-h-screen bg-[var(--background)] text-[var(--foreground)]">
      <a
        href="#main-content"
        className="visually-hidden fixed top-3 start-3 z-50 rounded-[var(--radius-control)] bg-[var(--primary)] px-3 py-2 text-xs font-medium text-[var(--primary-foreground)]"
      >
        {t("app.skipToContent")}
      </a>

      <div className="mx-auto flex max-w-4xl flex-col gap-5 px-4 py-5 sm:px-6 sm:py-7">
        {/* Minimal Vercel Header */}
        <header className="flex flex-wrap items-center justify-between gap-4 border-b border-[var(--border)] pb-4">
          <div className="flex min-w-0 items-center gap-3">
            <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-[var(--radius-control)] border border-[var(--border)] bg-[var(--card)] [box-shadow:var(--shadow-card)]">
              <Images className="h-4 w-4 text-[var(--foreground)]" aria-hidden="true" />
            </div>
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <h1 className="text-lg sm:text-xl font-semibold tracking-[-0.025em] leading-tight">
                  {t("app.title")}
                </h1>
                {!inDesktop && <Badge variant="secondary">{t("app.previewBadge")}</Badge>}
              </div>
              <p className="mt-0.5 text-xs sm:text-sm text-[var(--muted-foreground)]">
                {t("app.subtitle")}
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <div className="flex items-center gap-1.5">
              <Globe className="h-4 w-4 text-[var(--muted-foreground)]" aria-hidden="true" />
              <label htmlFor={langSelectId} className="visually-hidden">
                {t("controls.language")}
              </label>
              <select
                id={langSelectId}
                aria-label={t("controls.language")}
                value={locale}
                onChange={(e) => void i18n.changeLanguage(e.target.value as SupportedLocale)}
                className="min-h-9 rounded-[var(--radius-control)] border border-[var(--border)] bg-[var(--card)] px-2.5 py-1.5 text-xs sm:text-sm text-[var(--foreground)]"
              >
                <option value="en">English</option>
                <option value="he">עברית</option>
              </select>
            </div>

            <div className="flex items-center gap-1.5">
              <ThemeIcon className="h-4 w-4 text-[var(--muted-foreground)]" aria-hidden="true" />
              <label htmlFor={themeSelectId} className="visually-hidden">
                {t("controls.theme")}
              </label>
              <select
                id={themeSelectId}
                aria-label={t("controls.theme")}
                value={theme}
                onChange={(e) => setTheme(e.target.value as ThemeMode)}
                className="min-h-9 rounded-[var(--radius-control)] border border-[var(--border)] bg-[var(--card)] px-2.5 py-1.5 text-xs sm:text-sm text-[var(--foreground)]"
              >
                <option value="system">{t("controls.themeSystem")}</option>
                <option value="light">{t("controls.themeLight")}</option>
                <option value="dark">{t("controls.themeDark")}</option>
              </select>
            </div>
          </div>
        </header>

        {/* Responsive 4-step wizard bar */}
        <Stepper
          currentStep={step}
          maxReachedIndex={maxReachedIndex}
          isRunning={isRunning}
          onSelectStep={(next) => setStep(next)}
        />

        {/* Active Step */}
        <main ref={mainRef} id="main-content" tabIndex={-1} className="outline-none">
          {step === "source" && (
            <SourceStep
              zips={zips}
              outputDir={outputDir}
              isDragActive={isDragActive}
              ignoredCount={ignoredCount}
              locale={locale}
              onChooseZips={() => void handleChooseZips()}
              onChooseFolder={() => void handleChooseFolder()}
              onRemoveZip={(path) => setZips((prev) => prev.filter((z) => z.path !== path))}
              onClearZips={() => {
                setZips([]);
                setIgnoredCount(0);
              }}
              onOutputDirChange={setOutputDir}
              onChooseOutputDir={() => void handleChooseOutputDir()}
              onBrowserDropFiles={(paths) => void mergeExpandedPaths(paths)}
              onContinue={() => {
                setStep("options");
                setMaxReachedIndex((prev) => Math.max(prev, 1));
              }}
            />
          )}

          {step === "options" && (
            <OptionsStep
              outputStructure={outputStructure}
              duplicateHandling={duplicateHandling}
              albumStrategy={albumStrategy}
              dryRun={dryRun}
              writeMetadata={writeMetadata}
              useExifFallback={useExifFallback}
              cpuParallelism={cpuParallelism}
              exiftoolParallelism={exiftoolParallelism}
              fallbackTimeZone={fallbackTimeZone}
              metadataEngineReady={appInfo?.metadataEngineReady ?? true}
              onOutputStructureChange={setOutputStructure}
              onDuplicateHandlingChange={setDuplicateHandling}
              onAlbumStrategyChange={setAlbumStrategy}
              onDryRunChange={setDryRun}
              onWriteMetadataChange={setWriteMetadata}
              onUseExifFallbackChange={setUseExifFallback}
              onCpuParallelismChange={setCpuParallelism}
              onExiftoolParallelismChange={setExiftoolParallelism}
              onFallbackTimeZoneChange={setFallbackTimeZone}
              onBack={() => setStep("source")}
              onStart={() => void handleStart()}
            />
          )}

          {step === "run" && (
            <RunStep
              progress={progress}
              dryRun={dryRun}
              cancelling={cancelling}
              errorMessage={runError}
              locale={locale}
              onCancel={() => void handleCancel()}
              onBackToOptions={() => {
                setRunError(null);
                setStep("options");
              }}
            />
          )}

          {step === "summary" && report && (
            <SummaryStep
              report={report}
              outputDir={outputDir}
              locale={locale}
              exportNotice={exportNotice}
              onOpenFolder={() => void openOutputDirectory(outputDir)}
              onExport={(format) => void handleExport(format)}
              onNewRun={() => {
                setReport(null);
                setProgress(null);
                setExportNotice(null);
                setStep("source");
                setMaxReachedIndex(0);
              }}
            />
          )}
        </main>
      </div>
    </div>
  );
}

export default App;
