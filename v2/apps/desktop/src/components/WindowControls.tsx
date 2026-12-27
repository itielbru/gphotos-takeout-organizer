import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Copy, Minus, Square, X } from "lucide-react";
import { useTranslation } from "react-i18next";

const BUTTON =
  "inline-flex h-full w-[46px] items-center justify-center text-[var(--foreground)] transition-colors focus-visible:!outline-offset-[-2px]";

/**
 * Minimize / maximize / close for the frameless Windows window. They stay in
 * the physical top-right corner, in that order, in both text directions.
 */
export function WindowControls() {
  const { t } = useTranslation();
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    const appWindow = getCurrentWindow();
    let disposed = false;
    let unlisten: (() => void) | undefined;
    const sync = () =>
      void appWindow.isMaximized().then((value) => {
        if (!disposed) setMaximized(value);
      });
    sync();
    void appWindow.onResized(sync).then((stop) => {
      if (disposed) stop();
      else unlisten = stop;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  const toggleLabel = maximized ? t("window.restore") : t("window.maximize");
  const MaximizeIcon = maximized ? Copy : Square;

  return (
    <div dir="ltr" className="absolute right-0 top-0 flex h-full">
      <button
        type="button"
        className={`${BUTTON} hover:bg-[var(--surface-hover)]`}
        aria-label={t("window.minimize")}
        title={t("window.minimize")}
        onClick={() => void getCurrentWindow().minimize()}
      >
        <Minus className="h-4 w-4" aria-hidden="true" />
      </button>
      <button
        type="button"
        className={`${BUTTON} hover:bg-[var(--surface-hover)]`}
        aria-label={toggleLabel}
        title={toggleLabel}
        onClick={() => void getCurrentWindow().toggleMaximize()}
      >
        <MaximizeIcon className="h-3.5 w-3.5" aria-hidden="true" />
      </button>
      <button
        type="button"
        className={`${BUTTON} hover:bg-[#c42b1c] hover:text-white`}
        aria-label={t("window.close")}
        title={t("window.close")}
        onClick={() => void getCurrentWindow().close()}
      >
        <X className="h-4 w-4" aria-hidden="true" />
      </button>
    </div>
  );
}
