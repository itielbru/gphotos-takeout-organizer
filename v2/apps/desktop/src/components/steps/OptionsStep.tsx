import { useId } from "react";
import { ChevronDown, ChevronRight, Folder, Image, Play } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { AlbumStrategy, DuplicateHandling, OutputStructure } from "../../lib/types";
import { cn } from "../../lib/utils";
import { Button } from "../ui/button";
import { ROW, ROW_LABEL } from "../ui/layout";
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "../ui/card";
import { Switch } from "../ui/switch";

const STRUCTURES: readonly OutputStructure[] = ["YearMonth", "Albums", "Flat"];
const DUPLICATES: readonly DuplicateHandling[] = ["KeepBest", "KeepAll"];
const ALBUMS: readonly AlbumStrategy[] = ["Shortcut", "Duplicate", "JsonManifest", "Nothing"];

export interface OptionsStepProps {
  outputStructure: OutputStructure;
  duplicateHandling: DuplicateHandling;
  albumStrategy: AlbumStrategy;
  dryRun: boolean;
  writeMetadata: boolean;
  useExifFallback: boolean;
  cpuParallelism: number;
  exiftoolParallelism: number;
  fallbackTimeZone: string;
  metadataEngineReady: boolean;
  onOutputStructureChange: (v: OutputStructure) => void;
  onDuplicateHandlingChange: (v: DuplicateHandling) => void;
  onAlbumStrategyChange: (v: AlbumStrategy) => void;
  onDryRunChange: (v: boolean) => void;
  onWriteMetadataChange: (v: boolean) => void;
  onUseExifFallbackChange: (v: boolean) => void;
  onCpuParallelismChange: (v: number) => void;
  onExiftoolParallelismChange: (v: number) => void;
  onFallbackTimeZoneChange: (v: string) => void;
  onBack: () => void;
  onStart: () => void;
}

interface ChoiceRowProps<T extends string> {
  label: string;
  values: readonly T[];
  selected: T;
  getTitle: (v: T) => string;
  getDescription: (v: T) => string;
  onChange: (v: T) => void;
  /** Replaces the description sentence under the choices. */
  getExample?: (v: T) => readonly string[];
}

/** Segmented choice built on native radios; only the selected option is explained. */
function ChoiceRow<T extends string>({
  label,
  values,
  selected,
  getTitle,
  getDescription,
  onChange,
  getExample,
}: ChoiceRowProps<T>) {
  const name = useId();
  const hintId = `${name}-hint`;
  return (
    <div className={ROW}>
      <h3 id={name} className={ROW_LABEL}>
        {label}
      </h3>
      <div className="min-w-0">
        <div
          role="radiogroup"
          aria-labelledby={name}
          aria-describedby={hintId}
          className={cn(
            "gap-1 rounded-[var(--radius-card)] border border-[var(--border)] bg-[var(--surface-hover)] p-1",
            // four choices sit two by two when narrow, so none is left alone on a row
            values.length > 3 ? "grid grid-cols-2 sm:flex" : "flex flex-wrap",
          )}
        >
          {values.map((val) => (
            <label
              key={val}
              className={cn(
                "relative flex min-h-8 flex-1 cursor-pointer items-center justify-center whitespace-nowrap rounded-[var(--radius-control)] px-3 text-center text-sm font-medium transition-colors has-[:focus-visible]:outline-2 has-[:focus-visible]:outline-offset-2 has-[:focus-visible]:outline-[var(--focus-ring)]",
                val === selected
                  ? "bg-[var(--card)] font-semibold text-[var(--primary)] ring-1 ring-[var(--border-strong)] [box-shadow:0_1px_4px_rgba(0,0,0,0.16)]"
                  : "text-[var(--muted-foreground)] hover:bg-[var(--surface-hover)]",
              )}
            >
              <input
                type="radio"
                name={name}
                value={val}
                checked={val === selected}
                onChange={() => onChange(val)}
                className="absolute inset-0 cursor-pointer opacity-0"
              />
              {getTitle(val)}
            </label>
          ))}
        </div>
        {getExample ? (
          <div
            id={hintId}
            className="mt-1 rounded-[var(--radius-control)] border border-[var(--border)] bg-[var(--surface-subtle)] px-2 py-0.5 text-center text-xs text-[var(--muted-foreground)]"
          >
            <span className="visually-hidden">{getDescription(selected)}: </span>
            <span dir="ltr" className="inline-flex flex-wrap items-center justify-center gap-1">
              {getExample(selected).map((part, index, parts) => (
                <span key={part} className="inline-flex items-center gap-1">
                  {index > 0 && <ChevronRight className="h-3 w-3" aria-hidden="true" />}
                  {index < parts.length - 1 ? (
                    <Folder className="h-3 w-3" aria-hidden="true" />
                  ) : (
                    <Image className="h-3 w-3" aria-hidden="true" />
                  )}
                  <bdi>{part}</bdi>
                </span>
              ))}
            </span>
          </div>
        ) : (
          <p id={hintId} className="mt-1 text-xs text-[var(--muted-foreground)]">
            {getDescription(selected)}
          </p>
        )}
      </div>
    </div>
  );
}

export function OptionsStep({
  outputStructure,
  duplicateHandling,
  albumStrategy,
  dryRun,
  writeMetadata,
  useExifFallback,
  cpuParallelism,
  exiftoolParallelism,
  fallbackTimeZone,
  metadataEngineReady,
  onOutputStructureChange,
  onDuplicateHandlingChange,
  onAlbumStrategyChange,
  onDryRunChange,
  onWriteMetadataChange,
  onUseExifFallbackChange,
  onCpuParallelismChange,
  onExiftoolParallelismChange,
  onFallbackTimeZoneChange,
  onBack,
  onStart,
}: OptionsStepProps) {
  const { t } = useTranslation();
  const dryRunId = useId();
  const writeMetaId = useId();
  const exifFallbackId = useId();
  const cpuId = useId();
  const metaWorkersId = useId();
  const tzId = useId();
  const tzHintId = useId();

  return (
    <Card>
      <CardHeader>
        <CardTitle>{t("options.title")}</CardTitle>
        <CardDescription>{t("options.description")}</CardDescription>
      </CardHeader>

      <CardContent>
        <ChoiceRow
          label={t("options.structureLabel")}
          values={STRUCTURES}
          selected={outputStructure}
          getTitle={(v) => t(`options.structure.${v}.title`)}
          getDescription={(v) => t(`options.structure.${v}.description`)}
          onChange={onOutputStructureChange}
          getExample={(v) =>
            v === "YearMonth"
              ? ["2024", "07", "IMG_0412.jpg"]
              : v === "Albums"
                ? [t("options.exampleAlbum"), "IMG_0412.jpg"]
                : [t("options.exampleFlat"), "IMG_0412.jpg"]
          }
        />

        <ChoiceRow
          label={t("options.duplicatesLabel")}
          values={DUPLICATES}
          selected={duplicateHandling}
          getTitle={(v) => t(`options.duplicates.${v}.title`)}
          getDescription={(v) => t(`options.duplicates.${v}.description`)}
          onChange={onDuplicateHandlingChange}
        />

        {outputStructure !== "Albums" && (
          <ChoiceRow
            label={t("options.albumsLabel")}
            values={ALBUMS}
            selected={albumStrategy}
              getTitle={(v) => t(`options.albums.${v}.title`)}
            getDescription={(v) => t(`options.albums.${v}.description`)}
            onChange={onAlbumStrategyChange}
          />
        )}

        {/* Dry run switch */}
        <div className={ROW}>
          <label htmlFor={dryRunId} className={cn(ROW_LABEL, "cursor-pointer")}>
            {t("options.dryRunLabel")}
          </label>
          <div className="flex items-center justify-between gap-4">
            <span className="text-xs text-[var(--muted-foreground)]">
              {t("options.dryRunDescription")}
            </span>
            <Switch id={dryRunId} checked={dryRun} onCheckedChange={onDryRunChange} />
          </div>
        </div>

        {/* Shown outside Advanced so it is seen before starting */}
        {writeMetadata && !metadataEngineReady && (
          <p
            role="status"
            className="rounded-[var(--radius-control)] border border-[var(--warning)]/30 bg-[var(--warning-soft)] px-3 py-2 text-xs text-[var(--warning)]"
          >
            {t("options.metadataUnavailable")}
          </p>
        )}

        {/* Collapsible Advanced Options (ROADMAP 3.3, native <details>/<summary>) */}
        <details className="disclosure-panel overflow-hidden">
          <summary className="group flex items-center gap-2.5 py-2.5">
            <ChevronDown
              className="disclosure-chevron h-4 w-4 shrink-0 text-[var(--muted-foreground)]"
              aria-hidden="true"
            />
            <span className="flex flex-col">
              <span className="text-sm font-medium text-[var(--foreground)] group-hover:text-[var(--primary)]">
                {t("options.advancedTitle")}
              </span>
              <span className="text-xs text-[var(--muted-foreground)]">
                {t("options.advancedHint")}
              </span>
            </span>
          </summary>

          <div className={"space-y-4 border-t border-[var(--border)] py-4"}>
            <div className="flex items-center justify-between gap-4">
              <label htmlFor={writeMetaId} className="cursor-pointer space-y-0.5">
                <span className="block text-xs sm:text-sm font-medium text-[var(--foreground)]">
                  {t("options.writeMetadataLabel")}
                </span>
                <span className="block text-xs text-[var(--muted-foreground)]">
                  {t("options.writeMetadataDescription")}
                </span>
              </label>
              <Switch
                id={writeMetaId}
                checked={writeMetadata}
                onCheckedChange={onWriteMetadataChange}
              />
            </div>

            <div className="flex items-center justify-between gap-4 border-t border-[var(--border)] pt-3.5">
              <label htmlFor={exifFallbackId} className="cursor-pointer space-y-0.5">
                <span className="block text-xs sm:text-sm font-medium text-[var(--foreground)]">
                  {t("options.exifFallbackLabel")}
                </span>
                <span className="block text-xs text-[var(--muted-foreground)]">
                  {t("options.exifFallbackDescription")}
                </span>
              </label>
              <Switch
                id={exifFallbackId}
                checked={useExifFallback}
                onCheckedChange={onUseExifFallbackChange}
              />
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-4 border-t border-[var(--border)] pt-3.5">
              <div className="space-y-1.5">
                <div className="flex items-center justify-between text-xs">
                  <label htmlFor={cpuId} className="font-medium text-[var(--foreground)]">
                    {t("options.cpuParallelismLabel")}
                  </label>
                  <span className="font-mono-geist tabular-nums text-[var(--muted-foreground)]">
                    {cpuParallelism}
                  </span>
                </div>
                <input
                  id={cpuId}
                  type="range"
                  min={1}
                  max={16}
                  value={cpuParallelism}
                  onChange={(e) => onCpuParallelismChange(Number(e.target.value))}
                  className="w-full"
                />
              </div>

              <div className="space-y-1.5">
                <div className="flex items-center justify-between text-xs">
                  <label htmlFor={metaWorkersId} className="font-medium text-[var(--foreground)]">
                    {t("options.exifParallelismLabel")}
                  </label>
                  <span className="font-mono-geist tabular-nums text-[var(--muted-foreground)]">
                    {exiftoolParallelism}
                  </span>
                </div>
                <input
                  id={metaWorkersId}
                  type="range"
                  min={1}
                  max={8}
                  value={exiftoolParallelism}
                  disabled={!writeMetadata}
                  onChange={(e) => onExiftoolParallelismChange(Number(e.target.value))}
                  className="w-full disabled:opacity-40"
                />
              </div>
            </div>

            <div className="space-y-1.5 border-t border-[var(--border)] pt-3.5">
              <label htmlFor={tzId} className="block text-xs font-medium text-[var(--foreground)]">
                {t("options.timezoneLabel")}
              </label>
              <input
                id={tzId}
                type="text"
                dir="ltr"
                value={fallbackTimeZone}
                aria-describedby={tzHintId}
                onChange={(e) => onFallbackTimeZoneChange(e.target.value)}
                className="bidi-path font-mono-geist min-h-9 w-full rounded-[var(--radius-control)] border border-[var(--border)] bg-[var(--card)] px-3 py-1.5 text-xs text-[var(--foreground)]"
              />
              <p id={tzHintId} className="text-xs text-[var(--muted-foreground)]">
                {t("options.timezoneHint")}
              </p>
            </div>
          </div>
        </details>
      </CardContent>

      <CardFooter>
        <Button variant="secondary" onClick={onBack}>
          {t("options.back")}
        </Button>
        <Button onClick={onStart}>
          <Play className="h-3.5 w-3.5 rtl:-scale-x-100" aria-hidden="true" />
          {dryRun ? t("options.startDryRun") : t("options.start")}
        </Button>
      </CardFooter>
    </Card>
  );
}
