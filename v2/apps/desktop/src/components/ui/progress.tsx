import { cn } from "../../lib/utils";

export interface ProgressProps {
  value: number;
  label: string;
  className?: string;
}

export function Progress({ value, label, className }: ProgressProps) {
  const clamped = Math.max(0, Math.min(100, Math.round(value)));
  return (
    <div
      role="progressbar"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={clamped}
      className={cn(
        "relative h-2 w-full overflow-hidden rounded-[var(--radius-pill)] bg-[var(--surface-subtle)] border border-[var(--border)]",
        className,
      )}
    >
      <div
        className="h-full rounded-[var(--radius-pill)] bg-[var(--primary)] transition-[width] duration-200"
        style={{ width: `${clamped}%` }}
      />
    </div>
  );
}
