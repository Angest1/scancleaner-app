/**
 * Compares each file of `locales/` with `en.json`.
 * Usage: pnpm check-translations
 *
 * Fails with an invalid file or with variables that do not match; missing and extra keys are only
 * warnings, because a missing text is shown in English.
 */
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const dir = path.resolve(
  process.argv[2] ?? path.join(path.dirname(fileURLToPath(import.meta.url)), "..", "locales"),
);
const BASE = "en";
const SHOWN = 20;

let failed = false;

function fail(message) {
  failed = true;
  console.error(`  error: ${message}`);
}

function warn(title, keys) {
  if (keys.length === 0) return;
  console.warn(`  warning: ${title}: ${keys.length}`);
  for (const key of keys.slice(0, SHOWN)) console.warn(`    ${key}`);
  if (keys.length > SHOWN) console.warn(`    and ${keys.length - SHOWN} more`);
}

/** Key to text, or `null` if the file is not valid. */
function load(file) {
  let json;
  try {
    // Some editors add a BOM.
    json = JSON.parse(fs.readFileSync(path.join(dir, file), "utf8").replace(/^\uFEFF/, ""));
  } catch (e) {
    fail(`${file} is not a valid file: ${e.message}`);
    return null;
  }
  const texts = new Map();
  const visit = (node, prefix) => {
    if (typeof node === "string") texts.set(prefix, node);
    else if (node && typeof node === "object" && !Array.isArray(node)) {
      for (const [key, value] of Object.entries(node))
        visit(value, prefix ? `${prefix}.${key}` : key);
    } else fail(`${file}: "${prefix}" must be a text.`);
  };
  visit(json, "");
  if (texts.has("")) {
    fail(`${file} must be an object.`);
    return null;
  }
  return texts;
}

const variables = (text) =>
  [...new Set(text.match(/\{[A-Za-z0-9_]+\}/g) ?? [])].sort().join(" ") || "none";

function isLanguageCode(code) {
  try {
    return Intl.getCanonicalLocales(code)[0] === code;
  } catch {
    return false;
  }
}

const registry = load("index.json") ?? new Map();
const base = load(`${BASE}.json`) ?? new Map();
const codes = fs
  .readdirSync(dir)
  .filter((f) => f.endsWith(".json") && f !== "index.json")
  .map((f) => f.slice(0, -".json".length))
  .sort();

for (const code of registry.keys()) {
  if (!codes.includes(code)) fail(`index.json lists "${code}", but ${code}.json does not exist.`);
}

for (const code of codes) {
  console.log(`${code}.json`);
  if (!isLanguageCode(code)) fail(`"${code}" is not a language code, such as "fr" or "pt-BR".`);
  if (!registry.has(code))
    console.warn("  warning: not in index.json, so the app does not offer it.");
  const texts = code === BASE ? base : load(`${code}.json`);
  if (!texts) continue;

  warn(
    "missing keys, shown in English",
    [...base.keys()].filter((k) => !texts.has(k)),
  );
  warn(
    "extra keys, not in en.json",
    [...texts.keys()].filter((k) => !base.has(k)),
  );
  for (const [key, text] of texts) {
    if (!base.has(key)) continue;
    const expected = variables(base.get(key));
    const found = variables(text);
    if (expected !== found) fail(`"${key}" has variables ${found}, but en.json has ${expected}.`);
  }
  console.log(`  ${[...texts.keys()].filter((k) => base.has(k)).length} of ${base.size} texts`);
}

if (failed) process.exitCode = 1;
else console.log("Translations are valid.");
