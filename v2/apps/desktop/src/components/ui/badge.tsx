import * as React from "react";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "../../lib/utils";

const badgeVariants = cva(
  "inline-flex items-center gap-1 rounded-[var(--radius-pill)] border px-2.5 py-0.5 text-xs font-medium whitespace-nowrap",
  {
    variants: {
      variant: {
        default: "border-transparent bg-[var(--primary)] text-[var(--primary-foreground)]",
        secondary: "border-[var(--border)] bg-[var(--surface-subtle)] text-[var(--foreground)]",
        success: "border-[var(--success)]/30 bg-[var(--success-soft)] text-[var(--success)]",
        warning: "border-[var(--warning)]/30 bg-[var(--warning-soft)] text-[var(--warning)]",
        destructive:
          "border-[var(--destructive)]/30 bg-[var(--destructive-soft)] text-[var(--destructive)]",
      },
    },
    defaultVariants: {
      variant: "secondary",
    },
  },
);

export interface BadgeProps
  extends React.HTMLAttributes<HTMLSpanElement>,
    VariantProps<typeof badgeVariants> {}

export function Badge({ className, variant, ...props }: BadgeProps) {
  return <span className={cn(badgeVariants({ variant, className }))} {...props} />;
}
