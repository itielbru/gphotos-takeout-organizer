import { Check } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { WizardStep } from "../lib/types";
import { cn } from "../lib/utils";

const STEPS: readonly WizardStep[] = ["source", "options", "run", "summary"];

export interface StepperProps {
  currentStep: WizardStep;
  maxReachedIndex: number;
  isRunning: boolean;
  onSelectStep: (step: WizardStep) => void;
}

export function Stepper({ currentStep, maxReachedIndex, isRunning, onSelectStep }: StepperProps) {
  const { t } = useTranslation();
  const activeIndex = STEPS.indexOf(currentStep);

  return (
    <nav
      aria-label={t("stepper.ariaLabel")}
    >
      <ol className="grid grid-cols-4 gap-1 sm:flex sm:justify-center">
        {STEPS.map((step, idx) => {
          const isActive = idx === activeIndex;
          const isCompleted = idx < activeIndex;
          const canNavigate = !isRunning && idx <= maxReachedIndex && step !== "run";

          return (
            <li key={step} className="min-w-0">
              <button
                type="button"
                disabled={!canNavigate && !isActive}
                aria-current={isActive ? "step" : undefined}
                onClick={() => {
                  if (canNavigate && !isActive) onSelectStep(step);
                }}
                className={cn(
                  "flex w-full min-h-9 flex-col items-center justify-center gap-0.5 rounded-[var(--radius-control)] px-1 py-1 text-center text-xs sm:flex-row sm:gap-2 sm:rounded-[var(--radius-pill)] sm:px-3 sm:text-start sm:text-sm font-medium transition-colors",
                  isActive
                    ? "bg-[var(--primary)] text-[var(--primary-foreground)]"
                    : isCompleted
                      ? "text-[var(--foreground)] hover:bg-[var(--surface-hover)] cursor-pointer"
                      : canNavigate
                        ? "text-[var(--muted-foreground)] hover:bg-[var(--surface-hover)] cursor-pointer"
                        : "text-[var(--muted-foreground)] cursor-default",
                )}
              >
                <span
                  aria-hidden="true"
                  className={cn(
                    "flex h-5 w-5 shrink-0 items-center justify-center rounded-full border text-xs tabular-nums",
                    isActive
                      ? "border-current"
                      : isCompleted
                        ? "border-[var(--success)] text-[var(--success)]"
                        : "border-[var(--border-strong)]",
                  )}
                >
                  {isCompleted ? <Check className="h-3 w-3" /> : idx + 1}
                </span>
                <span className="max-w-full truncate">{t(`steps.${step}`)}</span>
              </button>
            </li>
          );
        })}
      </ol>
    </nav>
  );
}
