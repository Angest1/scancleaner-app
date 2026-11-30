import { act, render, screen } from "@testing-library/react";
import { useTranslation } from "react-i18next";
import { afterEach, describe, expect, it } from "vitest";
import en from "../../locales/en.json";
import es from "../../locales/es.json";
import { formatBytes, formatPercent } from "./format";
import i18n, { LANGUAGES, formatNumber, setLanguage, t } from "./i18n";
import { categoryLabel, logCategoryLabel, statusLabel } from "./labels";
import { tx } from "./messages";

type Node = { [key: string]: string | Node };

function flat(node: Node, prefix = "", out = new Map<string, string>()) {
  for (const [key, value] of Object.entries(node)) {
    const path = prefix ? `${prefix}.${key}` : key;
    if (typeof value === "string") out.set(path, value);
    else flat(value, path, out);
  }
  return out;
}

const variables = (text: string | undefined) =>
  [...new Set(text?.match(/\{[^}]*\}/g) ?? [])].sort();

const english = flat(en);
const spanish = flat(es);

const sources = import.meta.glob<string>(["../**/*.{ts,tsx}", "!../**/*.test.*"], {
  eager: true,
  query: "?raw",
  import: "default",
});

afterEach(async () => {
  i18n.removeResourceBundle("es", "extra");
  await setLanguage("es");
});

describe("locale files", () => {
  it("have the same keys and variables in English and Spanish", () => {
    expect([...spanish.keys()].sort()).toEqual([...english.keys()].sort());
    const different = [...english].filter(
      ([key, text]) => variables(text).join() !== variables(spanish.get(key)).join(),
    );
    expect(different).toEqual([]);
  });

  it("have every key that the window uses", () => {
    const exists = (key: string) =>
      english.has(key) || (english.has(`${key}_one`) && english.has(`${key}_other`));
    const used = Object.values(sources).flatMap((code) => [
      ...[...code.matchAll(/\bt\(\s*"([^"]+)"/g)].map((m) => m[1]),
      ...[...code.matchAll(/i18nKey="([^"]+)"/g)].map((m) => m[1]),
      ...[...code.matchAll(/\[\[([\w.-]+)(?:\||\]\])/g)].map((m) => m[1]),
    ]);
    expect(used.length).toBeGreaterThan(500);
    expect(used.filter((key) => key.includes(".") && !exists(key))).toEqual([]);
  });

  it("offers the languages of the registry", () => {
    expect(LANGUAGES).toEqual({ en: "English", es: "Español" });
  });
});

describe("translation", () => {
  it("shows the English text of a key that is missing in Spanish", () => {
    i18n.addResource("en", "translation", "test.onlyInEnglish", "Freed {freedSize}");
    expect(t("test.onlyInEnglish", { freedSize: "2 GB" })).toBe("Freed 2 GB");
    expect(tx("[[test.onlyInEnglish|freedSize=2 GB]]")).toBe("Freed 2 GB");
  });

  it("falls back to English for a language that is not in the registry", async () => {
    await setLanguage("fr");
    expect(i18n.language).toBe("en");
    expect(document.documentElement.lang).toBe("en");
  });

  it("changes what is on screen when the language changes", async () => {
    function Sample() {
      const { t } = useTranslation();
      return (
        <p>
          {t("common.cancel")} {tx("[[scan.phase.completed]]")} {formatBytes(1536)}
        </p>
      );
    }
    render(<Sample />);
    expect(screen.getByText("Cancelar Completado 1,50 KB")).toBeTruthy();
    await act(() => setLanguage("en"));
    expect(screen.getByText("Cancel Completed 1.50 KB")).toBeTruthy();
  });

  it("uses only the singular and the plural of the files", async () => {
    expect(t("scheduled.card.rules", { count: 1 })).toBe("1 regla");
    expect(t("scheduled.card.rules", { count: 1_000_000 })).toBe("1.000.000 reglas");
    await setLanguage("en");
    expect(t("scheduled.card.rules", { count: 0 })).toBe("0 rules");
    expect(t("scheduled.card.rules", { count: 12_345 })).toBe("12,345 rules");
  });

  it("formats numbers in the active language", async () => {
    expect(formatNumber(1234567.5)).toBe("1.234.567,5");
    expect(formatPercent(12.34)).toMatch(/^12,3\s%$/);
    await setLanguage("en");
    expect(formatNumber(1234567.5)).toBe("1,234,567.5");
    expect(formatPercent(12.34)).toBe("12.3%");
  });
});

describe("messages of the engine", () => {
  it("translates the key, the typed values and the nested messages", () => {
    const inner = "[[scan.phase.scanning|path=C%3A%5CA%26B]]";
    expect(tx(inner)).toBe("Escaneando C:\\A&B…");
    const nested = `[[toast.run.category|category=${encodeURIComponent(
      "[[categories.rule.sistema]]",
    )}&size=%01b2048]]`;
    expect(tx(nested)).toContain("Sistema");
    expect(tx(nested)).toContain("2,00 KB");
    expect(tx("[[scan.note.accessDenied|drive=C%3A&count=%01n1]]")).toContain("1 carpeta sin");
  });

  it("leaves plain and unknown texts as they are", () => {
    expect(tx("Acceso denegado (os error 5)")).toBe("Acceso denegado (os error 5)");
    expect(tx("[[no.such.key]]")).toBe("[[no.such.key]]");
    expect(tx(null)).toBe("");
  });

  it("names the codes of the log", () => {
    expect(statusLabel("failed")).toBe("Falló");
    expect(statusLabel("something_new")).toBe("something_new");
    expect(categoryLabel("Node")).toBe("Node");
    expect(logCategoryLabel("dev:sistema")).toBe("Dev: Sistema");
  });
});
