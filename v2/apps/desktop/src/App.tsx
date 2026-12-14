import { useEffect, useState } from "react";
import { Globe, Monitor, Moon, Sun } from "lucide-react";
import { useTranslation } from "react-i18next";
import { directionFor, type SupportedLocale } from "./i18n";

export type ThemeMode = "system" | "light" | "dark";

const STEPS = ["source", "options", "run", "summary"] as const;

export function App() {
  const { t, i18n } = useTranslation();
  const [theme, setTheme] = useState<ThemeMode>("system");

  const locale: SupportedLocale = i18n.language.startsWith("he") ? "he" : "en";
  const dir = directionFor(locale);

  useEffect(() => {
    document.documentElement.lang = locale;
    document.documentElement.dir = dir;
  }, [locale, dir]);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  const handleLocaleChange = (next: SupportedLocale) => {
    void i18n.changeLanguage(next);
  };

  const ThemeIcon = theme === "light" ? Sun : theme === "dark" ? Moon : Monitor;

  return (
    <div
      dir={dir}
      className="min-h-screen px-6 py-8"
      style={{ backgroundColor: "var(--surface-bg)", color: "var(--text-primary)" }}
    >
      <div className="mx-auto max-w-3xl space-y-8">
        <header className="flex flex-wrap items-start justify-between gap-4 border-b pb-5" style={{ borderColor: "var(--border-default)" }}>
          <div className="space-y-1">
            <h1 className="text-2xl font-semibold tracking-tight">{t("app.title")}</h1>
            <p className="text-sm" style={{ color: "var(--text-muted)" }}>
              {t("app.subtitle")}
            </p>
          </div>

          <div className="flex items-center gap-3">
            <label className="flex items-center gap-1.5 text-sm">
              <Globe className="h-4 w-4" aria-hidden="true" />
              <span className="sr-only">{t("controls.language")}</span>
              <select
                aria-label={t("controls.language")}
                value={locale}
                onChange={(e) => handleLocaleChange(e.target.value as SupportedLocale)}
                className="rounded-md border px-2.5 py-1.5 text-sm"
                style={{
                  backgroundColor: "var(--surface-card)",
                  borderColor: "var(--border-default)",
                  color: "var(--text-primary)",
                }}
              >
                <option value="en">English</option>
                <option value="he">עברית</option>
              </select>
            </label>

            <label className="flex items-center gap-1.5 text-sm">
              <ThemeIcon className="h-4 w-4" aria-hidden="true" />
              <span className="sr-only">{t("controls.theme")}</span>
              <select
                aria-label={t("controls.theme")}
                value={theme}
                onChange={(e) => setTheme(e.target.value as ThemeMode)}
                className="rounded-md border px-2.5 py-1.5 text-sm"
                style={{
                  backgroundColor: "var(--surface-card)",
                  borderColor: "var(--border-default)",
                  color: "var(--text-primary)",
                }}
              >
                <option value="system">{t("controls.themeSystem")}</option>
                <option value="light">{t("controls.themeLight")}</option>
                <option value="dark">{t("controls.themeDark")}</option>
              </select>
            </label>
          </div>
        </header>

        <nav aria-label="Wizard steps" className="flex flex-wrap items-center gap-3">
          {STEPS.map((step, idx) => (
            <div
              key={step}
              className="flex items-center gap-2 rounded-full border px-3 py-1 text-sm"
              style={{
                backgroundColor: idx === 0 ? "var(--accent)" : "var(--surface-card)",
                borderColor: idx === 0 ? "var(--accent)" : "var(--border-default)",
                color: idx === 0 ? "var(--accent-foreground)" : "var(--text-muted)",
              }}
            >
              <span>{idx + 1}</span>
              <span>{t(`steps.${step}`)}</span>
            </div>
          ))}
        </nav>

        <main
          className="rounded-xl border p-6"
          style={{
            backgroundColor: "var(--surface-card)",
            borderColor: "var(--border-default)",
          }}
        >
          <p className="text-sm" style={{ color: "var(--text-muted)" }}>
            {t("status.ready")}
          </p>
        </main>
      </div>
    </div>
  );
}

export default App;
