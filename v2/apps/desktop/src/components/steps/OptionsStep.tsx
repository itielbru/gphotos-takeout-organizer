import { useId } from "react";
import { Check, ChevronDown, Play } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { AlbumStrategy, DuplicateHandling, OutputStructure } from "../../lib/types";
import { cn } from "../../lib/utils";
import { Button } from "../ui/button";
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

interface RadioCardGroupProps<T extends string> {
  label: string;
  values: readonly T[];
  selected: T;
  columnsClass?: string;
  getTitle: (v: T) => string;
  getDescription: (v: T) => string;
  onChange: (v: T) => void;
}

function RadioCardGroup<T extends string>({
  label,
  values,
  selected,
  columnsClass = "sm:grid-cols-3",
  getTitle,
  getDescription,
  onChange,
}: RadioCardGroupProps<T>) {
  const groupId = useId();
  return (
    <div className="space-y-2">
      <h3 id={groupId} className="text-xs font-medium text-[var(--muted-foreground)]">
        {label}
      </h3>
      <div
        role="radiogroup"
        aria-labelledby={groupId}
        className={cn("grid grid-cols-1 gap-2.5", columnsClass)}
      >
        {values.map((val) => {
          const isSelected = val === selected;
          return (
            <button
              key={val}
              type="button"
              role="radio"
              aria-checked={isSelected}
              onClick={() => onChange(val)}
              className={cn(
                "flex flex-col justify-between gap-1 rounded-[var(--radius-control)] border p-3.5 text-start transition-colors cursor-pointer",
                isSelected
                  ? "border-[var(--primary)] bg-[var(--surface-subtle)] [box-shadow:0_0_0_1px_var(--primary)]"
                  : "border-[var(--border)] bg-[var(--card)] hover:bg-[var(--surface-hover)] hover:border-[var(--border-strong)]",
              )}
            >
              <div className="flex w-full items-center justify-between gap-2">
                <span className="text-sm font-medium text-[var(--foreground)]">
                  {getTitle(val)}
                </span>
                <span
                  aria-hidden="true"
                  className={cn(
                    "flex h-4 w-4 shrink-0 items-center justify-center rounded-full border",
                    isSelected
                      ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-foreground)]"
                      : "border-[var(--border-strong)]",
                  )}
                >
                  {isSelected && <Check className="h-2.5 w-2.5" />}
                </span>
              </div>
              <p className="text-xs text-[var(--muted-foreground)] leading-relaxed">
                {getDescription(val)}
              </p>
            </button>
          );
        })}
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

      <CardContent className="space-y-6">
        <RadioCardGroup
          label={t("options.structureLabel")}
          values={STRUCTURES}
          selected={outputStructure}
          getTitle={(v) => t(`options.structure.${v}.title`)}
          getDescription={(v) => t(`options.structure.${v}.description`)}
          onChange={onOutputStructureChange}
        />

        <RadioCardGroup
          label={t("options.duplicatesLabel")}
          values={DUPLICATES}
          selected={duplicateHandling}
          columnsClass="sm:grid-cols-2"
          getTitle={(v) => t(`options.duplicates.${v}.title`)}
          getDescription={(v) => t(`options.duplicates.${v}.description`)}
          onChange={onDuplicateHandlingChange}
        />

        {outputStructure !== "Albums" && (
          <RadioCardGroup
            label={t("options.albumsLabel")}
            values={ALBUMS}
            selected={albumStrategy}
            columnsClass="sm:grid-cols-2"
            getTitle={(v) => t(`options.albums.${v}.title`)}
            getDescription={(v) => t(`options.albums.${v}.description`)}
            onChange={onAlbumStrategyChange}
          />
        )}

        {/* Dry run switch */}
        <div className="flex items-center justify-between gap-4 rounded-[var(--radius-control)] border border-[var(--border)] bg-[var(--surface-subtle)]/50 px-4 py-3">
          <label htmlFor={dryRunId} className="cursor-pointer space-y-0.5">
            <span className="block text-sm font-medium text-[var(--foreground)]">
              {t("options.dryRunLabel")}
            </span>
            <span className="block text-xs text-[var(--muted-foreground)]">
              {t("options.dryRunDescription")}
            </span>
          </label>
          <Switch id={dryRunId} checked={dryRun} onCheckedChange={onDryRunChange} />
        </div>

        {/* Collapsible Advanced Options (ROADMAP 3.3, native <details>/<summary>) */}
        <details className="disclosure-panel overflow-hidden rounded-[var(--radius-control)] border border-[var(--border)] bg-[var(--card)]">
          <summary className="flex items-center gap-2.5 px-4 py-3 hover:bg-[var(--surface-hover)] transition-colors">
            <ChevronDown
              className="disclosure-chevron h-4 w-4 shrink-0 text-[var(--muted-foreground)]"
              aria-hidden="true"
            />
            <span className="flex flex-col">
              <span className="text-sm font-medium text-[var(--foreground)]">
                {t("options.advancedTitle")}
              </span>
              <span className="text-xs text-[var(--muted-foreground)]">
                {t("options.advancedHint")}
              </span>
            </span>
          </summary>

          <div className="space-y-4 border-t border-[var(--border)] bg-[var(--surface-subtle)]/40 p-4">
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

            {writeMetadata && !metadataEngineReady && (
              <p
                role="status"
                className="rounded-[var(--radius-control)] border border-[var(--warning)]/30 bg-[var(--warning-soft)] px-3 py-2 text-xs text-[var(--warning)]"
              >
                {t("options.metadataUnavailable")}
              </p>
            )}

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
          <Play className="h-3.5 w-3.5" aria-hidden="true" />
          {dryRun ? t("options.startDryRun") : t("options.start")}
        </Button>
      </CardFooter>
    </Card>
  );
}
