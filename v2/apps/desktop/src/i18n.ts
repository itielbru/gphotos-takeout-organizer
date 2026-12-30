import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import en from "./locales/en.json";
import he from "./locales/he.json";

export type SupportedLocale = "en" | "he";

export function directionFor(locale: string): "rtl" | "ltr" {
  return locale.toLowerCase().startsWith("he") ? "rtl" : "ltr";
}

void i18n.use(initReactI18next).init({
  resources: {
    en: { translation: en },
    he: { translation: he },
  },
  // A saved choice overrides this once the app loads
  lng: /^(he|iw)\b/i.test(globalThis.navigator?.language ?? "") ? "he" : "en",
  fallbackLng: "en",
  interpolation: {
    escapeValue: false,
  },
});

export default i18n;
