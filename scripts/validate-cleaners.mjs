/**
 * Validates `cleaners/apps/*.json` against `cleaners/schema.json` and the safety rules that a
 * schema cannot say. No dependencies. The Rust engine applies the same rules again
 * (`src-tauri/src/community`), so a file that passes here is also accepted when the app loads it.
 * Usage: pnpm validate-cleaners [folder]
 *
 * Then it proves the checks are not vacuous: broken copies of a valid file must all be rejected.
 */
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const dir = path.resolve(process.argv[2] ?? path.join(root, "cleaners", "apps"));
const schema = JSON.parse(fs.readFileSync(path.join(root, "cleaners", "schema.json"), "utf8"));
const rules = JSON.parse(
  fs.readFileSync(path.join(root, "src-tauri", "src", "dev_cleaner", "rules.json"), "utf8"),
);
const never = rules.blacklistNever;
// Browsers have their own phase; same closed list as src-tauri/src/community/paths.rs.
const BROWSERS = new Set([
  "chrome",
  "chromium",
  "msedge",
  "edge",
  "mozilla",
  "firefox",
  "bravesoftware",
  "brave-browser",
  "opera software",
  "opera",
  "vivaldi",
  "yandex",
  "waterfox",
  "librewolf",
  "tor browser",
  "slimjet",
]);
// Cleaner ids a maintainer promoted to «seguro». Closed list, empty today; same as PROMOTABLE in mod.rs.
const PROMOTABLE = [];
const badSegment = (s) =>
  s === ".." ||
  s.endsWith(".") ||
  s.endsWith(" ") ||
  s.includes("~") ||
  BROWSERS.has(s.toLowerCase());
const GENERIC = new Set([
  "microsoft",
  "packages",
  "programs",
  "temp",
  "google",
  "mozilla",
  "low",
  "publishers",
  "connecteddevicesplatform",
  "d3dscache",
  "crashdumps",
  "history",
]);

/** The subset of JSON Schema the schema file uses. Returns a list of errors. */
function check(value, rule, at, errors) {
  const node = rule.$ref ? schema.$defs[rule.$ref.split("/").pop()] : rule;
  const err = (m) => errors.push(`${at}: ${m}`);
  if ("const" in node && value !== node.const) return err(`must be ${node.const}`);
  if (node.enum && !node.enum.includes(value)) return err(`must be one of ${node.enum.join(", ")}`);
  if (node.type === "string") {
    if (typeof value !== "string") return err("must be a text");
    if (node.minLength && value.length < node.minLength) err("too short");
    if (node.maxLength && value.length > node.maxLength) err("too long");
    // `(?i:...)` is not JavaScript: it is written as the `i` flag here.
    if (
      node.pattern &&
      !new RegExp(
        node.pattern.replace("(?i:", "(?:"),
        node.pattern.includes("(?i:") ? "i" : "",
      ).test(value)
    )
      err(`does not match ${node.pattern}`);
  } else if (node.type === "boolean") {
    if (typeof value !== "boolean") err("must be true or false");
  } else if (node.type === "array") {
    if (!Array.isArray(value)) return err("must be a list");
    if (node.minItems !== undefined && value.length < node.minItems)
      err(`at least ${node.minItems}`);
    if (node.maxItems !== undefined && value.length > node.maxItems)
      err(`at most ${node.maxItems}`);
    if (node.uniqueItems && new Set(value).size !== value.length) err("repeated items");
    value.forEach((v, i) => node.items && check(v, node.items, `${at}[${i}]`, errors));
  } else if (node.type === "object") {
    if (!value || typeof value !== "object" || Array.isArray(value))
      return err("must be an object");
    for (const k of node.required ?? []) if (!(k in value)) err(`missing «${k}»`);
    for (const [k, v] of Object.entries(value)) {
      if (node.properties?.[k]) check(v, node.properties[k], `${at}.${k}`, errors);
      else if (node.additionalProperties === false) err(`unknown field «${k}»`);
    }
  }
}

const segments = (p) => p.split("\\").slice(1);
const rootOf = (p) => p.split("%")[1].toUpperCase();
const lower = (a) => a.map((s) => s.toLowerCase());

function neverListHit(p) {
  const segs = lower(segments(p));
  const hit = (m) => `crosses the never list (${m}): ${p}`;
  for (const n of never.exactNames) if (segs.includes(n.toLowerCase())) return hit(n);
  for (const g of never.globPatterns.map((x) => x.toLowerCase()))
    for (const s of segs) {
      if (
        g === s ||
        (g.startsWith("*") && s.endsWith(g.slice(1))) ||
        (g.endsWith("*") && s.startsWith(g.slice(0, -1)))
      )
        return hit(g);
    }
  for (const d of never.dbDirNames) if (segs.includes(d.toLowerCase())) return hit(d);
  const joined = `\\${segs.join("\\")}`;
  if (joined.includes("\\data\\db")) return hit("data\\db");
  if (
    never.forbidDockerVolumes &&
    (/\\docker\\volumes|\\docker-desktop-data/.test(joined) || joined.endsWith(".vhdx"))
  )
    return hit("docker");
  const ext = segs.at(-1).includes(".") ? segs.at(-1).split(".").pop() : "";
  if (ext && never.sourceExtensions.some((e) => e.toLowerCase() === ext)) return hit(`.${ext}`);
  return null;
}

function appFolderError(p) {
  const segs = segments(p);
  if (segs.some(badSegment)) return `invalid folder name in ${p}`;
  const needs = segs[0]?.toLowerCase() === "packages" ? 2 : 1;
  if (segs.length < needs || (needs === 1 && GENERIC.has(segs[0].toLowerCase())))
    return `not the folder of an app: ${p}`;
  return null;
}

const inside = (route, app) =>
  rootOf(route) === rootOf(app) &&
  segments(route).length > segments(app).length &&
  lower(segments(app)).every((s, i) => s === segments(route)[i].toLowerCase());

const locale = (lang) => {
  const j = JSON.parse(
    fs.readFileSync(path.join(root, "locales", `${lang}.json`), "utf8").replace(/^\uFEFF/, ""),
  );
  return (key) => key.split(".").reduce((n, k) => n?.[k], j) !== undefined;
};
const hasText = { en: locale("en"), es: locale("es") };

/** Every error of one file, `taken` being the ids that already exist. */
function validate(file, name, taken, checkTexts = true) {
  const errors = [];
  check(file, schema, name, errors);
  if (errors.length) return errors; // the rest assumes the shape is right
  const bad = (m) => errors.push(`${name}: ${m}`);
  if (name && path.basename(name, ".json") !== file.id)
    bad(`id must match the file name («${file.id}»)`);
  if (
    !file.deteccion.carpetas?.length &&
    !file.deteccion.ejecutables?.length &&
    !file.deteccion.desinstalar?.length
  )
    bad("no way to detect the app");
  for (const p of [...(file.deteccion.carpetas ?? []), ...(file.deteccion.ejecutables ?? [])])
    if (segments(p).some(badSegment)) bad(`invalid folder name in ${p}`);
  for (const a of file.carpetasApp) appFolderError(a) && bad(appFolderError(a));
  for (const c of file.limpiadores) {
    const at = c.id;
    if (!(c.id === file.id || c.id.startsWith(`${file.id}-`)))
      bad(`${at}: the id must start with the id of the app`);
    if (taken.has(c.id)) bad(`${at}: duplicate id`);
    taken.add(c.id);
    for (const [field, kind] of [
      ["nombre", "name"],
      ["queSePierde", "loses"],
    ])
      if (c[field] !== `[[community.${c.id}.${kind}]]`)
        bad(`${at}: ${field} must be [[community.${c.id}.${kind}]]`);
    if (c.evidencia.texto !== `[[community.${c.id}.evidence]]`)
      bad(`${at}: evidencia.texto must be [[community.${c.id}.evidence]]`);
    if (checkTexts)
      for (const kind of ["name", "loses", "evidence"])
        for (const lang of ["en", "es"])
          if (!hasText[lang](`community.${c.id}.${kind}`))
            bad(`${at}: missing ${lang} text community.${c.id}.${kind}`);
    const promoted =
      c.promovidoPor !== undefined &&
      file.mantenedores.includes(c.promovidoPor) &&
      PROMOTABLE.includes(c.id);
    if ((c.nivel === "seguro") !== promoted)
      bad(`${at}: «seguro» needs promovidoPor (a maintainer), and promovidoPor needs «seguro»`);
    for (const r of c.rutas) {
      if (segments(r).some(badSegment)) bad(`${at}: invalid folder name in ${r}`);
      if (!file.carpetasApp.some((a) => inside(r, a)))
        bad(`${at}: ${r} is not strictly inside the folder of the app`);
      const hit = neverListHit(r);
      if (hit) bad(`${at}: ${hit}`);
    }
    const waiting = c.enabled === false;
    if (waiting && !c.todo) bad(`${at}: disabled without «TODO: verificar»`);
    if (!waiting && (c.todo || !c.evidencia.builds?.length))
      bad(`${at}: enabled needs evidencia.builds and no todo`);
  }
  return errors;
}

function loadIds() {
  return new Set(
    [...rules.rules, ...(rules.scheduledRules ?? []), ...(rules.gamingRules ?? [])].map(
      (r) => r.id,
    ),
  );
}

let failed = false;
const files = fs.readdirSync(dir).filter((f) => !f.startsWith("."));
if (files.length === 0) {
  console.error(`error: no cleaner files in ${dir}`);
  failed = true;
}
const taken = loadIds();
let valid;
for (const f of files.sort()) {
  let json;
  try {
    json = JSON.parse(fs.readFileSync(path.join(dir, f), "utf8"));
  } catch (e) {
    console.error(`error: ${f} is not valid JSON: ${e.message}`);
    failed = true;
    continue;
  }
  const errors = f.endsWith(".json")
    ? validate(json, f, taken)
    : [`${f}: only .json files are allowed`];
  for (const e of errors) console.error(`error: ${e}`);
  if (errors.length) failed = true;
  else valid ??= json;
}

// The checks above must reject broken files; otherwise they would pass anything.
if (valid) {
  const copy = () => JSON.parse(JSON.stringify(valid));
  const route = (r) => (v) => {
    v.limpiadores[0].rutas = [r];
  };
  const cases = {
    "route outside the allowed roots": route("C:\\Users\\x\\AppData\\Local\\Demo\\Cache"),
    "other variable": route("%USERPROFILE%\\Demo\\Cache"),
    "parent folder": route(`${valid.carpetasApp[0]}\\..\\..\\Windows`),
    wildcard: route(`${valid.carpetasApp[0]}\\*`),
    "the app folder itself": route(valid.carpetasApp[0]),
    "the root": route("%LOCALAPPDATA%"),
    "outside the app folder": route("%LOCALAPPDATA%\\OtherApp\\Cache"),
    "never list (.git)": route(`${valid.carpetasApp[0]}\\.git`),
    "never list (database)": route(`${valid.carpetasApp[0]}\\postgres`),
    registry: route("HKEY_CURRENT_USER\\Software\\Demo"),
    "command field": (v) => {
      v.limpiadores[0].comando = ["cmd", "/c", "del"];
    },
    "registry field": (v) => {
      v.limpiadores[0].registro = ["HKCU\\Software\\Demo"];
    },
    "duplicate id": () => {},
    "8.3 alias": route("%LOCALAPPDATA%\\MICROS~1\\Windows"),
    "8.3 alias inside the app folder": route(`${valid.carpetasApp[0]}\\CACHE~1`),
    "browser folder": route(`${valid.carpetasApp[0]}\\Chromium\\Cache`),
    "browser as app folder": (v) => {
      v.carpetasApp = ["%LOCALAPPDATA%\\BraveSoftware"];
      v.limpiadores[0].rutas = ["%LOCALAPPDATA%\\BraveSoftware\\Cache"];
    },
    "promoted by a maintainer outside the closed list": (v) => {
      v.limpiadores[0].nivel = "seguro";
      v.limpiadores[0].promovidoPor = v.mantenedores[0];
    },
    "level seguro without promotion": (v) => {
      v.limpiadores[0].nivel = "seguro";
    },
    "level nunca": (v) => {
      v.limpiadores[0].nivel = "nunca";
    },
    "disabled without TODO": (v) => {
      v.limpiadores[0].enabled = false;
    },
    "no maintainers": (v) => {
      v.mantenedores = [];
    },
    "literal text": (v) => {
      v.limpiadores[0].nombre = "My cleaner";
    },
    "app folder too generic": (v) => {
      v.carpetasApp = ["%LOCALAPPDATA%\\Microsoft"];
    },
  };
  for (const [name, mutate] of Object.entries(cases)) {
    const bad = copy();
    mutate(bad);
    const ids = loadIds();
    if (name === "duplicate id") ids.add(bad.limpiadores[0].id);
    if (validate(bad, "", ids, false).length === 0) {
      console.error(`error: self-test: «${name}» was accepted`);
      failed = true;
    }
  }
  if (validate(copy(), "", loadIds(), false).length !== 0) {
    console.error("error: self-test: a valid copy was rejected");
    failed = true;
  }
}

if (failed) process.exit(1);
console.log(`${files.length} cleaner files are valid.`);
