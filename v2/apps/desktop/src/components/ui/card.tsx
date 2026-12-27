import * as React from "react";
import { cn } from "../../lib/utils";

export function Card({ className, ...props }: React.HTMLAttributes<HTMLDivElement>) {
  return (
    <div
      className={cn(
        // A step sits straight on the window: no panel, and it fills the height
        "flex flex-1 flex-col text-[var(--foreground)]",
        className,
      )}
      {...props}
    />
  );
}

export function CardHeader({ className, ...props }: React.HTMLAttributes<HTMLDivElement>) {
  return <div className={cn("flex flex-col items-center gap-0.5 pt-3 text-center", className)} {...props} />;
}

export function CardTitle({ className, ...props }: React.HTMLAttributes<HTMLHeadingElement>) {
  return (
    <h2
      className={cn("text-[1.3rem] font-semibold tracking-[-0.02em] leading-snug", className)}
      {...props}
    />
  );
}

export function CardDescription({ className, ...props }: React.HTMLAttributes<HTMLParagraphElement>) {
  return <p className={cn("text-xs sm:text-sm text-[var(--muted-foreground)]", className)} {...props} />;
}

export function CardContent({ className, ...props }: React.HTMLAttributes<HTMLDivElement>) {
  return <div className={cn("py-2", className)} {...props} />;
}

export function CardFooter({ className, ...props }: React.HTMLAttributes<HTMLDivElement>) {
  return (
    <div
      className={cn(
        // Stays in view so the step's main action is reachable without scrolling
        "sticky bottom-0 z-20 mt-auto bg-[var(--card)]",
        // The divider runs the whole width of the window
        "before:absolute before:top-0 before:left-[calc(50%-50vw)] before:h-px before:w-screen before:bg-[var(--border)]",
        "flex flex-wrap items-center justify-between gap-3 py-2.5",
        className,
      )}
      {...props}
    />
  );
}
