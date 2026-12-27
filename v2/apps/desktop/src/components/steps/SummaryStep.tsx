import { useId, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  FolderOpen,
  RotateCcw,
  Search,
  XCircle,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import type { ExportNotice, FileOutcome, ProcessingReport } from "../../lib/types";
import { cn } from "../../lib/utils";
import { Badge } from "../ui/badge";
import { Button } from "../ui/button";
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "../ui/card";

type StatusFilter = "all" | "ok" | "duplicate" | "error" | "unmatched";

export interface SummaryStepProps {
  report: ProcessingReport;
  locale: string;
  exportNotice: ExportNotice | null;
  onOpenFolder: () => void;
  onExport: (format: "csv" | "json") => void;
  onNewRun: () => void;
}

function classifyOutcome(outcome: FileOutcome): "ok" | "duplicate" | "error" {
  if (outcome.error) return "error";
  if (outcome.isDuplicate) return "duplicate";
  return "ok";
}

export function SummaryStep({
  report,
  locale,
  exportNotice,
  onOpenFolder,
  onExport,
  onNewRun,
}: SummaryStepProps) {
  const { t } = useTranslation();
  const nf = new Intl.NumberFormat(locale);
  const searchId = useId();
  const dateFilterId = useId();
  const tableCaptionId = useId();
  const scrollParentRef = useRef<HTMLDivElement>(null);

  const [statusFilter, setStatusFilter] = useState<StatusFilter>("all");
  const [dateFilter, setDateFilter] = useState<string>("all");
  const [query, setQuery] = useState("");

  const counts = useMemo(() => {
    let ok = 0;
    let duplicate = 0;
    let error = 0;
    let unmatched = 0;
    for (const o of report.outcomes) {
      const cls = classifyOutcome(o);
      if (cls === "error") error += 1;
      else if (cls === "duplicate") duplicate += 1;
      else ok += 1;
      if (!o.matched) unmatched += 1;
    }
    return { all: report.outcomes.length, ok, duplicate, error, unmatched };
  }, [report.outcomes]);

  const availableDateSources = useMemo(() => {
    const set = new Set<string>();
    for (const o of report.outcomes) {
      if (o.dateSource) set.add(o.dateSource);
    }
    return Array.from(set).sort();
  }, [report.outcomes]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return report.outcomes.filter((o) => {
      const cls = classifyOutcome(o);
      if (statusFilter === "ok" && cls !== "ok") return false;
      if (statusFilter === "duplicate" && cls !== "duplicate") return false;
      if (statusFilter === "error" && cls !== "error") return false;
      if (statusFilter === "unmatched" && o.matched) return false;
      if (dateFilter !== "all" && o.dateSource !== dateFilter) return false;
      if (q) {
        const hay = [o.fileName, o.sourceFolder, o.destinationPath ?? "", o.error ?? ""]
          .join(" ")
          .toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [report.outcomes, statusFilter, dateFilter, query]);

  const virtualizer = useVirtualizer({
    count: filtered.length,
    getScrollElement: () => scrollParentRef.current,
    estimateSize: () => 36,
    overscan: 10,
    initialRect: { width: 800, height: 420 },
  });

  const virtualItems = virtualizer.getVirtualItems();
  const useVirtual = filtered.length > 100 && virtualItems.length > 0;
  const firstItem = useVirtual ? virtualItems[0] : undefined;
  const lastItem = useVirtual ? virtualItems[virtualItems.length - 1] : undefined;
  const topPadding = firstItem ? firstItem.start : 0;
  const bottomPadding = lastItem ? Math.max(0, virtualizer.getTotalSize() - lastItem.end) : 0;
  const visibleIndices = useVirtual
    ? virtualItems.map((v) => v.index)
    : filtered.slice(0, 100).map((_, idx) => idx);

  // Messages that belong to the run as a whole; per-file ones are in the table.
  const runMessages = useMemo(() => {
    const perFile = new Set(report.outcomes.map((o) => `${o.fileName}: ${o.error ?? ""}`));
    return report.errorMessages.filter((m) => !perFile.has(m));
  }, [report.errorMessages, report.outcomes]);
  const nothingNew = report.totalMedia > 0 && report.alreadyDone === report.totalMedia;

  const HeaderIcon = report.cancelled
    ? XCircle
    : report.errors > 0
      ? AlertTriangle
      : CheckCircle2;
  const headerTone = report.cancelled
    ? "text-[var(--warning)]"
    : report.errors > 0
      ? "text-[var(--warning)]"
      : "text-[var(--success)]";

  const title = report.cancelled
    ? t("summary.titleCancelled")
    : report.dryRun
      ? t("summary.titleDryRun")
      : report.errors > 0
        ? t("summary.titleWithErrors")
        : nothingNew
          ? t("summary.titleNothingNew")
          : t("summary.title");

  const description = report.cancelled
    ? t("summary.descriptionCancelled")
    : report.dryRun
      ? t("summary.descriptionDryRun")
      : report.errors > 0
        ? t("summary.descriptionWithErrors")
        : nothingNew
          ? t("summary.descriptionNothingNew")
          : t("summary.description");

  return (
    <Card>
      <CardHeader>
        <div className="flex items-center justify-center gap-2.5">
          <span
            className={cn(
              "flex h-9 w-9 shrink-0 items-center justify-center rounded-full",
              report.cancelled || report.errors > 0
                ? "bg-[var(--warning-soft)]"
                : "bg-[var(--success-soft)]",
            )}
          >
            <HeaderIcon className={cn("h-5 w-5", headerTone)} aria-hidden="true" />
          </span>
          <CardTitle>{title}</CardTitle>
        </div>
        <CardDescription>{description}</CardDescription>
      </CardHeader>

      <CardContent className="space-y-3">
        {report.alreadyDone > 0 && (
          <p
            role="status"
            className="rounded-[var(--radius-control)] border border-[var(--warning)]/30 bg-[var(--warning-soft)] px-3 py-2 text-xs text-[var(--warning)]"
          >
            {t("summary.alreadyDone", { count: report.alreadyDone })}
          </p>
        )}
        {runMessages.length > 0 && (
          <ul
            role="alert"
            className="max-h-24 overflow-auto rounded-[var(--radius-control)] border border-[var(--destructive)]/30 bg-[var(--destructive-soft)] px-3 py-2 text-xs text-[var(--destructive)]"
          >
            {runMessages.map((message) => (
              <li key={message} dir="auto" className="whitespace-pre-wrap break-words">
                {message}
              </li>
            ))}
          </ul>
        )}

        {/* KPI Cards */}
        <div className="grid grid-cols-2 overflow-hidden rounded-[var(--radius-card)] border border-[var(--border)] bg-[var(--surface-subtle)]/60 sm:grid-cols-4 sm:divide-x sm:divide-[var(--border)]">
          <div className="px-3 py-1.5 text-center">
            <div className="text-xs text-[var(--muted-foreground)]">{t("summary.stats.total")}</div>
            <div className="font-mono-geist text-2xl font-semibold tabular-nums">
              {nf.format(report.totalMedia)}
            </div>
          </div>

          <div className="px-3 py-1.5 text-center">
            <div className="text-xs text-[var(--muted-foreground)]">
              {t("summary.stats.metadata")}
            </div>
            <div className="font-mono-geist text-2xl font-semibold tabular-nums text-[var(--success)]">
              {nf.format(report.metadataWritten)}
            </div>
          </div>

          <div className="px-3 py-1.5 text-center">
            <div className="text-xs text-[var(--muted-foreground)]">
              {t("summary.stats.duplicates")}
            </div>
            <div className="font-mono-geist text-2xl font-semibold tabular-nums text-[var(--warning)]">
              {report.dryRun ? "—" : nf.format(report.duplicates)}
            </div>
          </div>

          <div className="px-3 py-1.5 text-center">
            <div className="text-xs text-[var(--muted-foreground)]">
              {t("summary.stats.errors")}
            </div>
            <div
              className={cn(
                "font-mono-geist text-2xl font-semibold tabular-nums",
                report.errors > 0 ? "text-[var(--destructive)]" : "text-[var(--foreground)]",
              )}
            >
              {nf.format(report.errors)}
            </div>
          </div>
        </div>

        {/* Per-file results viewer (ROADMAP 3.2) */}
        {!nothingNew && (
          <div className="space-y-3 border-t border-[var(--border)] pt-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 id={tableCaptionId} className="text-sm font-semibold text-[var(--foreground)]">
                {t("summary.viewerTitle")}
              </h3>

              <div className="flex flex-wrap items-center gap-1.5">
                {(["all", "ok", "duplicate", "error", "unmatched"] as const).map((key) => {
                  const active = statusFilter === key;
                  return (
                    <button
                      key={key}
                      type="button"
                      aria-pressed={active}
                      onClick={() => setStatusFilter(key)}
                      className={cn(
                        "inline-flex min-h-8 items-center justify-center rounded-[var(--radius-pill)] border px-3 pt-0.5 text-xs font-medium transition-colors cursor-pointer",
                        active
                          ? "border-transparent bg-[var(--primary)] text-[var(--primary-foreground)]"
                          : "border-[var(--border)] bg-[var(--card)] text-[var(--muted-foreground)] hover:bg-[var(--surface-hover)] hover:text-[var(--foreground)]",
                      )}
                    >
                      {t(`summary.filters.${key}`, { count: counts[key] })}
                    </button>
                  );
                })}
              </div>
            </div>

            {/* Search & date-source controls */}
            <div className="flex flex-col gap-3 sm:flex-row">
              <div className="relative flex-1">
                <label htmlFor={searchId} className="visually-hidden">
                  {t("summary.searchLabel")}
                </label>
                <Search
                  className="pointer-events-none absolute top-1/2 start-3 h-3.5 w-3.5 -translate-y-1/2 text-[var(--muted-foreground)]"
                  aria-hidden="true"
                />
                <input
                  id={searchId}
                  type="search"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder={t("summary.searchPlaceholder")}
                  className="min-h-9 w-full rounded-[var(--radius-control)] border border-[var(--border)] bg-[var(--card)] ps-8 pe-3 py-1.5 text-xs sm:text-sm text-[var(--foreground)] placeholder:text-[var(--muted-foreground)]"
                />
              </div>

              <div className="sm:w-48">
                <label htmlFor={dateFilterId} className="visually-hidden">
                  {t("summary.dateSourceLabel")}
                </label>
                <select
                  id={dateFilterId}
                  value={dateFilter}
                  onChange={(e) => setDateFilter(e.target.value)}
                  className="min-h-9 w-full rounded-[var(--radius-control)] border border-[var(--border)] bg-[var(--card)] px-2.5 py-1.5 text-xs sm:text-sm text-[var(--foreground)]"
                >
                  <option value="all">{t("summary.dateSources.all")}</option>
                  {availableDateSources.map((src) => (
                    <option key={src} value={src}>
                      {t(`summary.dateSources.${src}`, { defaultValue: src })}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            {/* Virtualized responsive table */}
            <div
              ref={scrollParentRef}
              tabIndex={0}
              role="region"
              aria-labelledby={tableCaptionId}
              className="results-table-region max-h-[max(140px,calc(100vh-476px))] overflow-auto rounded-[var(--radius-control)] border border-[var(--border)] bg-[var(--card)]"
            >
              {filtered.length === 0 ? (
                <p className="px-4 py-8 text-center text-xs text-[var(--muted-foreground)]">
                  {t("summary.emptyResults")}
                </p>
              ) : (
                <table className="results-table w-full border-collapse text-start text-xs">
                  <caption className="visually-hidden">{t("summary.viewerCaption")}</caption>
                  <thead className="sticky top-0 z-10 border-b border-[var(--border)] bg-[var(--surface-subtle)] text-[var(--muted-foreground)]">
                    <tr>
                      <th scope="col" className="px-2 py-1.5 font-medium text-start">
                        {t("summary.columns.file")}
                      </th>
                      <th scope="col" className="px-2 py-1.5 font-medium text-start">
                        {t("summary.columns.destination")}
                      </th>
                      <th scope="col" className="px-2 py-1.5 font-medium text-start">
                        {t("summary.columns.dateSource")}
                      </th>
                      <th scope="col" className="px-2 py-1.5 font-medium text-start">
                        {t("summary.columns.status")}
                      </th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-[var(--border)]">
                    {topPadding > 0 && (
                      <tr aria-hidden="true">
                        <td colSpan={4} style={{ height: `${topPadding}px`, padding: 0 }} />
                      </tr>
                    )}
                    {visibleIndices.map((rowIndex) => {
                      const row = filtered[rowIndex];
                      if (!row) return null;
                      const cls = classifyOutcome(row);
                      // A file can be organized and still fail at writing its metadata.
                      const partial = cls === "error" && row.destinationPath != null;
                      const badgeVariant = partial
                        ? "warning"
                        : cls === "error"
                          ? "destructive"
                          : cls === "duplicate"
                            ? "warning"
                            : "success";
                      const statusLabel = partial
                        ? t("summary.status.partial")
                        : cls === "error"
                          ? t("summary.status.error")
                          : cls === "duplicate"
                            ? t("summary.status.duplicate")
                            : row.planned
                              ? t("summary.status.planned")
                              : t("summary.status.organized");
                      const dateLabel = row.dateSource
                        ? t(`summary.dateSources.${row.dateSource}`, {
                            defaultValue: row.dateSource,
                          })
                        : "—";

                      return (
                        <tr
                          key={`${row.sourceFolder}/${row.fileName}-${rowIndex}`}
                          data-index={rowIndex}
                          ref={useVirtual ? virtualizer.measureElement : undefined}
                          className="results-row hover:bg-[var(--surface-hover)]/70 transition-colors"
                        >
                          <td
                            data-label={t("summary.columns.file")}
                            className="px-2 py-1.5 max-w-[220px]"
                          >
                            <span
                              dir="ltr"
                              title={row.fileName}
                              className="bidi-path font-mono-geist block truncate text-[var(--foreground)]"
                            >
                              {row.fileName}
                            </span>
                          </td>
                          <td
                            data-label={t("summary.columns.destination")}
                            className="px-2 py-1.5 max-w-[260px]"
                          >
                            <span
                              dir="ltr"
                              title={row.destinationPath ?? "—"}
                              className="bidi-path font-mono-geist block truncate text-[var(--muted-foreground)]"
                            >
                              {row.destinationPath ?? (row.error ? "" : "—")}
                            </span>
                            {row.error && (
                              <span dir="auto" className="block break-words text-[var(--destructive)]">
                                {row.error}
                              </span>
                            )}
                          </td>
                          <td
                            data-label={t("summary.columns.dateSource")}
                            className="px-2 py-1.5 whitespace-nowrap text-[var(--foreground)]"
                          >
                            {dateLabel}
                          </td>
                          <td data-label={t("summary.columns.status")} className="px-2 py-1.5">
                            <Badge variant={badgeVariant}>{statusLabel}</Badge>
                          </td>
                        </tr>
                      );
                    })}
                    {bottomPadding > 0 && (
                      <tr aria-hidden="true">
                        <td colSpan={4} style={{ height: `${bottomPadding}px`, padding: 0 }} />
                      </tr>
                    )}
                  </tbody>
                </table>
              )}
            </div>
          </div>
        )}
      </CardContent>

      <CardFooter>
        {exportNotice && (
          <p
            role="status"
            className={cn(
              "w-full rounded-[var(--radius-control)] border px-3 py-1.5 text-xs",
              exportNotice.kind === "ok"
                ? "border-[var(--success)]/30 bg-[var(--success-soft)] text-[var(--success)]"
                : "border-[var(--destructive)]/30 bg-[var(--destructive-soft)] text-[var(--destructive)]",
            )}
          >
            {exportNotice.kind === "ok"
              ? t("summary.exportSuccess")
              : t(exportNotice.action === "open" ? "summary.openError" : "summary.exportError", {
                  message: exportNotice.message,
                })}
          </p>
        )}

        <div className="flex flex-wrap items-center gap-2">
          {!report.dryRun && (
            <Button size="sm" onClick={onOpenFolder}>
              <FolderOpen className="h-3.5 w-3.5" aria-hidden="true" />
              {t("summary.openFolder")}
            </Button>
          )}
          <Button variant="secondary" size="sm" onClick={() => onExport("csv")}>
            <Download className="h-3.5 w-3.5" aria-hidden="true" />
            {t("summary.exportCsv")}
          </Button>
          <Button variant="secondary" size="sm" onClick={() => onExport("json")}>
            <Download className="h-3.5 w-3.5" aria-hidden="true" />
            {t("summary.exportJson")}
          </Button>
        </div>
        <Button variant="ghost" size="sm" onClick={onNewRun}>
          <RotateCcw className="h-3.5 w-3.5" aria-hidden="true" />
          {t("summary.newRun")}
        </Button>
      </CardFooter>
    </Card>
  );
}
