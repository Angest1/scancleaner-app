/// <reference types="vite/client" />
import i18n, { type FormatterModule, type Resource, type ResourceLanguage } from "i18next";
import { initReactI18next } from "react-i18next";
import index from "../../locales/index.json";

/** Whatever is missing in another language is shown in this one. */
export const BASE_LANGUAGE = "en";

/** Registry of languages: code and the name shown in Settings. */
export const LANGUAGES: Record<string, string> = index;

const files = import.meta.glob<ResourceLanguage>("../../locales/*.json", {
  eager: true,
  import: "default",
});

const resources: Resource = {};
for (const code of Object.keys(LANGUAGES)) {
  const translation = files[`../../locales/${code}.json`];
  if (translation) resources[code] = { translation };
}

/** The numbers inside a text follow the active language. */
const numbers: FormatterModule = {
  type: "formatter",
  init() {},
  add() {},
  addCached() {},
  format: (value) => (typeof value === "number" ? formatNumber(value) : value),
};

i18n
  .use(numbers)
  .use(initReactI18next)
  .init({
    resources,
    lng: BASE_LANGUAGE,
    fallbackLng: BASE_LANGUAGE,
    initAsync: false,
    returnNull: false,
    // React already escapes what it renders.
    interpolation: { prefix: "{", suffix: "}", escapeValue: false, alwaysFormat: true },
  });

// The files only have `one` and `other`; Spanish uses `many` for the millions.
i18n.services.pluralResolver.getSuffix = (code: string, count: number) =>
  new Intl.PluralRules(code).select(count) === "one" ? "_one" : "_other";

export const t = i18n.t;

/** Without `decimals`, as many as the number has, up to two. */
export function formatNumber(value: number, decimals?: number): string {
  return new Intl.NumberFormat(i18n.language, {
    minimumFractionDigits: decimals ?? 0,
    maximumFractionDigits: decimals ?? 2,
  }).format(value);
}

export async function setLanguage(code: string): Promise<void> {
  await i18n.changeLanguage(code in LANGUAGES ? code : BASE_LANGUAGE);
  document.documentElement.lang = i18n.language;
}

export default i18n;
