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
      <ol className="mx-auto grid grid-cols-4 gap-1 rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-subtle)] p-1 sm:flex sm:w-fit sm:rounded-[var(--radius-pill)]">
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
                  "flex w-full min-h-8 flex-col items-center justify-center gap-0.5 rounded-[var(--radius-control)] px-1 py-1 text-center text-xs sm:flex-row sm:gap-1.5 sm:rounded-[var(--radius-pill)] sm:px-3.5 sm:text-start sm:text-sm font-medium transition-colors",
                  isActive
                    ? "bg-[var(--primary)] text-[var(--primary-foreground)]"
                    : isCompleted
                      ? "text-[var(--foreground)] hover:bg-[var(--surface-hover)] cursor-pointer"
                      : canNavigate
                        ? "text-[var(--muted-foreground)] hover:bg-[var(--surface-hover)] cursor-pointer"
                        : "text-[var(--muted-foreground)] cursor-default",
                )}
              >
                {isCompleted && (
                  <Check className="h-4 w-4 shrink-0 text-[var(--success)]" aria-hidden="true" />
                )}
                <span className="max-w-full truncate">{t(`steps.${step}`)}</span>
              </button>
            </li>
          );
        })}
      </ol>
    </nav>
  );
}
