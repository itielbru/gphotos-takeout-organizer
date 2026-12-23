import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { Settings } from "lucide-react";
import { Button } from "./ui/button";

/** A gear button that opens a small panel for app preferences. */
export function SettingsMenu({ label, children }: { label: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const panelId = useId();
  const rootRef = useRef<HTMLDivElement>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: PointerEvent) => {
      if (!rootRef.current?.contains(e.target as Node)) setOpen(false);
    };
    const onKeyDown = (e: KeyboardEvent) => {
      // Escape inside an open dropdown closes only the dropdown
      if (e.key !== "Escape" || (e.target as Element).closest?.("option")) return;
      setOpen(false);
      buttonRef.current?.focus();
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open]);

  return (
    <div
      ref={rootRef}
      className="relative"
      // Tabbing out of the panel closes it
      onBlur={(e) => {
        if (e.relatedTarget && !e.currentTarget.contains(e.relatedTarget)) setOpen(false);
      }}
    >
      <Button
        ref={buttonRef}
        variant="ghost"
        size="icon"
        className="-me-2"
        aria-label={label}
        title={label}
        aria-expanded={open}
        aria-controls={open ? panelId : undefined}
        onClick={() => setOpen((v) => !v)}
      >
        <Settings className="h-5 w-5" aria-hidden="true" />
      </Button>
      {open && (
        <div
          id={panelId}
          role="group"
          aria-label={label}
          className="absolute end-0 top-full z-30 mt-1 w-56 space-y-3 rounded-[var(--radius-card)] border border-[var(--border)] bg-[var(--card)] p-3 [box-shadow:0_8px_24px_-6px_rgba(0,0,0,0.25)]"
        >
          {children}
        </div>
      )}
    </div>
  );
}
