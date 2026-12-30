import { useId, useState } from "react";
import { Archive, FolderOpen, FolderPlus, Trash2, Upload, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { SelectedZip } from "../../lib/types";
import { cn, displayBaseName, formatBytes } from "../../lib/utils";
import { Button } from "../ui/button";
import { ROW, ROW_LABEL } from "../ui/layout";
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "../ui/card";

export interface SourceStepProps {
  zips: SelectedZip[];
  outputDir: string;
  isDragActive: boolean;
  ignoredCount: number;
  locale: string;
  onChooseZips: () => void;
  onChooseFolder: () => void;
  onRemoveZip: (path: string) => void;
  onClearZips: () => void;
  onOutputDirChange: (dir: string) => void;
  onChooseOutputDir: () => void;
  onBrowserDropFiles: (paths: string[]) => void;
  onContinue: () => void;
}

export function SourceStep({
  zips,
  outputDir,
  isDragActive,
  ignoredCount,
  locale,
  onChooseZips,
  onChooseFolder,
  onRemoveZip,
  onClearZips,
  onOutputDirChange,
  onChooseOutputDir,
  onBrowserDropFiles,
  onContinue,
}: SourceStepProps) {
  const { t } = useTranslation();
  const outputId = useId();
  const [validationError, setValidationError] = useState<"validationNoZips" | "validationNoOutput" | null>(
    null,
  );
  const [htmlDragOver, setHtmlDragOver] = useState(false);

  const totalBytes = zips.reduce((acc, z) => acc + (z.sizeBytes ?? 0), 0);
  const hasKnownSize = zips.some((z) => z.sizeBytes != null);
  const highlighted = isDragActive || htmlDragOver;

  const handleContinue = () => {
    if (zips.length === 0) {
      setValidationError("validationNoZips");
      return;
    }
    if (outputDir.trim().length === 0) {
      setValidationError("validationNoOutput");
      return;
    }
    setValidationError(null);
    onContinue();
  };

  return (
    <Card>
      <CardHeader>
        <CardTitle>{t("source.title")}</CardTitle>
        <CardDescription>{t("source.description")}</CardDescription>
      </CardHeader>

      <CardContent className="divide-y divide-[var(--border)]">
        <div className={ROW}>
          <h3 className="visually-hidden">{t("source.filesLabel")}</h3>
          <div className="min-w-0 space-y-3">
        {/* Drop Zone */}
        <div
          onDragOver={(e) => {
            e.preventDefault();
            setHtmlDragOver(true);
          }}
          onDragLeave={() => setHtmlDragOver(false)}
          onDrop={(e) => {
            e.preventDefault();
            setHtmlDragOver(false);
            const names = Array.from(e.dataTransfer.files).map((f) => f.name);
            if (names.length > 0) {
              onBrowserDropFiles(names);
            }
          }}
          className={cn(
            "flex flex-col items-center justify-center gap-1.5 rounded-[var(--radius-card)] border border-dashed px-5 py-3 text-center transition-colors",
            highlighted
              ? "border-[var(--primary)] bg-[var(--surface-hover)]"
              : "border-[var(--primary)]/45 bg-[var(--primary)]/5",
          )}
        >
          <span className="flex h-10 w-10 items-center justify-center rounded-full bg-[var(--primary)]/10 text-[var(--primary)]">
            <Upload className="h-5 w-5" aria-hidden="true" />
          </span>
          <div className="space-y-1">
            <p className="text-sm font-medium text-[var(--foreground)]">
              {highlighted ? t("source.dropActive") : t("source.dropTitle")}
            </p>
            <p className="text-xs text-[var(--muted-foreground)]">{t("source.dropSubtitle")}</p>
          </div>
          <div className="flex flex-wrap items-center justify-center gap-2 pt-1">
            <Button variant="secondary" size="sm" onClick={onChooseZips}>
              <Archive className="h-3.5 w-3.5" aria-hidden="true" />
              {t("source.chooseZips")}
            </Button>
            <Button variant="secondary" size="sm" onClick={onChooseFolder}>
              <FolderPlus className="h-3.5 w-3.5" aria-hidden="true" />
              {t("source.chooseFolder")}
            </Button>
          </div>
        </div>

        {/* Ignored non-ZIP notice */}
        {ignoredCount > 0 && (
          <p
            role="status"
            className="rounded-[var(--radius-control)] border border-[var(--warning)]/30 bg-[var(--warning-soft)] px-3 py-2 text-xs text-[var(--warning)]"
          >
            {t("source.ignoredNotice", { count: ignoredCount })}
          </p>
        )}

        {/* Selected ZIP archives list */}
        <div className="space-y-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="text-xs font-medium text-[var(--muted-foreground)]">
              {t("source.selectedHeading", { count: zips.length })}
            </h3>
            <div className="flex items-center gap-3">
              {hasKnownSize && zips.length > 0 && (
                <span
                  dir="ltr"
                  className="bidi-path font-mono-geist text-xs tabular-nums text-[var(--muted-foreground)]"
                >
                  {formatBytes(totalBytes, locale)}
                </span>
              )}
              {zips.length > 0 && (
                <Button variant="ghost" size="sm" className="-me-3" onClick={onClearZips}>
                  <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                  {t("source.clearAll")}
                </Button>
              )}
            </div>
          </div>

          <div className="overflow-hidden rounded-[var(--radius-control)] border border-[var(--border)] bg-[var(--card)]">
            {zips.length === 0 ? (
              <p className="px-4 py-3 text-center text-xs text-[var(--muted-foreground)]">
                {t("source.emptyList")}
              </p>
            ) : (
              <ul className="divide-y divide-[var(--border)] max-h-32 overflow-y-auto">
                {zips.map((zip) => {
                  const base = displayBaseName(zip.path);
                  return (
                    <li
                      key={zip.path}
                      className="flex items-center justify-between gap-3 px-3.5 py-1 text-xs"
                    >
                      <div className="flex min-w-0 items-center gap-2.5">
                        <Archive
                          className="h-3.5 w-3.5 shrink-0 text-[var(--muted-foreground)]"
                          aria-hidden="true"
                        />
                        {/* The folder part gives way first, so the file name stays readable */}
                        <span
                          dir="ltr"
                          title={zip.path}
                          className="bidi-path font-mono-geist flex min-w-0 text-[var(--foreground)]"
                        >
                          {zip.path.length > base.length && (
                            <span className="min-w-0 truncate">{zip.path.slice(0, -base.length)}</span>
                          )}
                          <span className="max-w-full shrink-0 truncate">{base}</span>
                        </span>
                      </div>
                      <div className="flex shrink-0 items-center gap-2">
                        {zip.sizeBytes != null && (
                          <span
                            dir="ltr"
                            className="bidi-path font-mono-geist tabular-nums text-[var(--muted-foreground)]"
                          >
                            {formatBytes(zip.sizeBytes, locale)}
                          </span>
                        )}
                        <Button
                          variant="ghost"
                          size="icon"
                          className="h-7 w-7 min-h-7 text-[var(--muted-foreground)] hover:text-[var(--destructive)]"
                          aria-label={t("source.removeFile", { name: base })}
                          onClick={() => onRemoveZip(zip.path)}
                        >
                          <X className="h-3.5 w-3.5" aria-hidden="true" />
                        </Button>
                      </div>
                    </li>
                  );
                })}
              </ul>
            )}
          </div>
        </div>

          </div>
        </div>

        {/* Output directory */}
        <div className={ROW}>
          <label htmlFor={outputId} className={ROW_LABEL}>
            {t("source.outputLabel")}
          </label>
          <div className="min-w-0 space-y-3">
          <div className="flex flex-col sm:flex-row gap-2">
            <input
              id={outputId}
              type="text"
              // Paths read left to right; the empty field follows the UI language
              dir={outputDir ? "ltr" : undefined}
              value={outputDir}
              onChange={(e) => {
                setValidationError(null);
                onOutputDirChange(e.target.value);
              }}
              placeholder={t("source.outputPlaceholder")}
              className={cn(
                outputDir && "bidi-path font-mono-geist",
                "min-h-9 flex-1 rounded-[var(--radius-control)] border border-[var(--border)] bg-[var(--surface-subtle)] px-3 py-1.5 text-xs text-[var(--foreground)] placeholder:text-[var(--muted-foreground)] focus:border-[var(--border-strong)]",
              )}
            />
            <Button variant="secondary" onClick={onChooseOutputDir} className="shrink-0">
              <FolderOpen className="h-4 w-4" aria-hidden="true" />
              {t("source.chooseOutput")}
            </Button>
          </div>

        {validationError &&
          (validationError === "validationNoZips" ? zips.length === 0 : !outputDir.trim()) && (
          <p
            role="alert"
            className="rounded-[var(--radius-control)] border border-[var(--destructive)]/30 bg-[var(--destructive-soft)] px-3 py-2 text-xs text-[var(--destructive)]"
          >
            {t(`source.${validationError}`)}
          </p>
        )}
          </div>
        </div>
      </CardContent>

      <CardFooter className="justify-center">
        <Button className="min-h-10 w-full max-w-72" onClick={handleContinue}>{t("source.continue")}</Button>
      </CardFooter>
    </Card>
  );
}
