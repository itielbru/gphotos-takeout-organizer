import { AlertCircle, Loader2, Square } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { ProcessingProgressEvent } from "../../lib/types";
import { formatDuration } from "../../lib/utils";
import { Badge } from "../ui/badge";
import { Button } from "../ui/button";
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "../ui/card";
import { Progress } from "../ui/progress";

export interface RunStepProps {
  progress: ProcessingProgressEvent | null;
  dryRun: boolean;
  cancelling: boolean;
  errorMessage: string | null;
  locale: string;
  onCancel: () => void;
  onBackToOptions: () => void;
}

export function RunStep({
  progress,
  dryRun,
  cancelling,
  errorMessage,
  locale,
  onCancel,
  onBackToOptions,
}: RunStepProps) {
  const { t } = useTranslation();
  const nf = new Intl.NumberFormat(locale);

  const total = progress?.total ?? 0;
  const processed = progress?.processed ?? 0;
  const percent = total > 0 ? Math.min(100, Math.round((processed / total) * 100)) : 0;
  const phaseKey = progress?.phase ?? "Indexing";
  const phaseText = t(`run.phases.${phaseKey}`, { defaultValue: phaseKey });

  if (errorMessage) {
    return (
      <Card>
        <CardHeader>
          <div className="flex items-center gap-2.5 text-[var(--destructive)]">
            <AlertCircle className="h-5 w-5 shrink-0" aria-hidden="true" />
            <CardTitle>{t("run.errorTitle")}</CardTitle>
          </div>
        </CardHeader>
        <CardContent>
          <p
            role="alert"
            className="rounded-[var(--radius-control)] border border-[var(--destructive)]/30 bg-[var(--destructive-soft)] p-3.5 text-xs sm:text-sm text-[var(--destructive)]"
          >
            {errorMessage}
          </p>
        </CardContent>
        <CardFooter className="justify-end">
          <Button variant="secondary" onClick={onBackToOptions}>
            {t("run.backToOptions")}
          </Button>
        </CardFooter>
      </Card>
    );
  }

  return (
    <Card>
      <CardHeader>
        <div className="flex flex-wrap items-center justify-center gap-2">
          <div className="flex items-center gap-2.5">
            <Loader2 className="h-4 w-4 animate-spin text-[var(--foreground)]" aria-hidden="true" />
            <CardTitle>{dryRun ? t("run.titleDryRun") : t("run.title")}</CardTitle>
          </div>
          {progress && progress.errors > 0 && (
            <Badge variant="destructive">
              {t("run.errorsCount", { count: progress.errors })}
            </Badge>
          )}
        </div>
        <CardDescription>{t("run.description")}</CardDescription>
      </CardHeader>

      <CardContent className="space-y-4">
        <div className="space-y-2">
          <div className="flex flex-col items-center gap-1 pt-2 text-sm">
            <span
              aria-hidden="true"
              className="order-first text-6xl font-bold tracking-[-0.03em] tabular-nums text-[var(--primary)]"
            >
              <bdi dir="ltr">{percent}%</bdi>
            </span>
            <span aria-live="polite" className="font-medium text-[var(--foreground)]">
              {phaseText}
            </span>
          </div>
          <Progress className="h-3" value={percent} label={t("run.progressLabel")} />
          {progress?.currentFile && (
            <div className="flex items-center gap-2 text-xs text-[var(--muted-foreground)] pt-1">
              <span className="shrink-0">{t("run.currentFile")}</span>
              <span dir="ltr" className="bidi-path font-mono-geist truncate text-[var(--foreground)]">
                {progress.currentFile}
              </span>
            </div>
          )}
        </div>

        <div className="grid grid-cols-1 overflow-hidden rounded-[var(--radius-card)] border border-[var(--border)] bg-[var(--surface-subtle)]/60 divide-y divide-[var(--border)] sm:grid-cols-3 sm:divide-y-0 sm:divide-x">
          <div className="p-3.5 text-center">
            <div className="text-xs text-[var(--muted-foreground)]">{t("run.processed")}</div>
            <div className="mt-1 font-mono-geist text-sm sm:text-base font-semibold tabular-nums">
              <bdi dir="ltr">
                {total > 0 ? `${nf.format(processed)} / ${nf.format(total)}` : "—"}
              </bdi>
            </div>
          </div>

          <div className="p-3.5 text-center">
            <div className="text-xs text-[var(--muted-foreground)]">{t("run.speed")}</div>
            <div className="mt-1 font-mono-geist text-sm sm:text-base font-semibold tabular-nums">
              {progress && progress.itemsPerSecond > 0
                ? t("run.speedUnit", { rate: nf.format(Math.round(progress.itemsPerSecond)) })
                : "—"}
            </div>
          </div>

          <div className="p-3.5 text-center">
            <div className="text-xs text-[var(--muted-foreground)]">{t("run.eta")}</div>
            <div className="mt-1 font-mono-geist text-sm sm:text-base font-semibold tabular-nums">
              {formatDuration(progress?.etaSeconds, locale)}
            </div>
          </div>
        </div>
      </CardContent>

      <CardFooter className="justify-center">
        <Button className="min-h-10 w-full max-w-72" variant="destructive" disabled={cancelling} onClick={onCancel}>
          <Square className="h-3.5 w-3.5" aria-hidden="true" />
          {cancelling ? t("run.cancelling") : t("run.cancel")}
        </Button>
      </CardFooter>
    </Card>
  );
}
