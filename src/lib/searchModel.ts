import type { RelativeUnit, SearchQuery, SearchRow, TypeCategoryKey } from "./ipcSearchTypes";

/** Wait after the last key before the search runs. */
export const SEARCH_DEBOUNCE_MS = 150;
/**
 * The index changes up to four times a second while something writes to the disk. The results
 * are asked for again at most this often, so the list does not flicker or burn the CPU.
 */
export const SEARCH_REFRESH_MS = 2_000;

export const TYPE_CATEGORIES: TypeCategoryKey[] = [
  "video",
  "image",
  "audio",
  "documents",
  "archives",
  "executables",
  "code",
  "other",
];

export const RELATIVE_UNITS: RelativeUnit[] = ["hours", "days", "weeks", "months", "years"];

export function emptyQuery(): SearchQuery {
  return {
    name: { text: "", mode: "contains" },
    extensions: [],
    categories: [],
    minBytes: null,
    maxBytes: null,
    modified: { after: null, before: null, within: null, olderThan: null },
    pathInclude: [],
    pathExclude: [],
    cloud: null,
    compressed: null,
    hidden: null,
    system: null,
    kind: "any",
    driveRoot: null,
    sort: { key: "size", descending: true },
  };
}

/** A saved query from an older version may miss fields: they come back as they are by default. */
export function normalizeQuery(q: Partial<SearchQuery> | null | undefined): SearchQuery {
  const base = emptyQuery();
  return {
    ...base,
    ...q,
    name: { ...base.name, ...q?.name },
    modified: { ...base.modified, ...q?.modified },
    sort: { ...base.sort, ...q?.sort },
  };
}

/** Number of filters in use, not counting the name (it has its own box). */
export function activeFilterCount(q: SearchQuery): number {
  const m = q.modified;
  return [
    q.extensions.length > 0,
    q.categories.length > 0,
    q.minBytes !== null || q.maxBytes !== null,
    m.after !== null || m.before !== null || m.within !== null || m.olderThan !== null,
    q.pathInclude.length > 0,
    q.pathExclude.length > 0,
    q.cloud !== null,
    q.compressed !== null,
    q.hidden !== null,
    q.system !== null,
    q.kind !== "any",
    q.driveRoot !== null,
  ].filter(Boolean).length;
}

/** The same rule as the engine: with no criterion nothing is searched. */
export function isQueryEmpty(q: SearchQuery): boolean {
  return q.name.text.trim() === "" && activeFilterCount({ ...q, driveRoot: null }) === 0;
}

/** Splits `log, txt; tmp` or one per line into clean items. */
export function splitList(text: string, separators: RegExp = /[\s,;]+/): string[] {
  return [...new Set(text.split(separators).map((s) => s.trim()))].filter((s) => s !== "");
}

const UNIT_BYTES = { KB: 1024, MB: 1024 ** 2, GB: 1024 ** 3 } as const;
export type SizeUnit = keyof typeof UNIT_BYTES;
export const SIZE_UNITS: SizeUnit[] = ["KB", "MB", "GB"];

/** `null` when the text is empty or not a number that is zero or more. */
export function parseSizeBytes(text: string, unit: SizeUnit): number | null {
  const n = Number(text.trim().replace(",", "."));
  if (text.trim() === "" || !Number.isFinite(n) || n < 0) return null;
  return Math.floor(n * UNIT_BYTES[unit]);
}

/** The biggest unit that shows the size without decimals, or KB as the smallest. */
export function bytesToField(bytes: number | null): { text: string; unit: SizeUnit } {
  if (bytes === null) return { text: "", unit: "MB" };
  for (const unit of ["GB", "MB"] as const) {
    if (bytes >= UNIT_BYTES[unit] && bytes % UNIT_BYTES[unit] === 0) {
      return { text: String(bytes / UNIT_BYTES[unit]), unit };
    }
  }
  return { text: String(Math.round((bytes / 1024) * 100) / 100), unit: "KB" };
}

/** Unix seconds of the start of a local day (`yyyy-mm-dd`), or `null`. */
export function dayStart(day: string): number | null {
  const d = new Date(`${day}T00:00:00`);
  return Number.isNaN(d.getTime()) ? null : Math.floor(d.getTime() / 1000);
}

/** Unix seconds of the last second of a local day. */
export function dayEnd(day: string): number | null {
  const d = new Date(`${day}T23:59:59`);
  return Number.isNaN(d.getTime()) ? null : Math.floor(d.getTime() / 1000);
}

export function toDay(seconds: number | null): string {
  if (seconds === null) return "";
  const d = new Date(seconds * 1000);
  const two = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
}

export function isFolderRow(row: SearchRow): boolean {
  return row.kind === "dir" || row.kind === "junction";
}

/**
 * Drops every path that sits inside another one of the list: deleting the folder already deletes
 * what is in it, and the second item would only fail.
 */
export function dropNested(paths: string[]): string[] {
  const norm = (p: string) => p.replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();
  const items = paths.map((p) => ({ p, n: norm(p) })).sort((a, b) => a.n.length - b.n.length);
  // Shortest first, so every folder is decided before what is inside it. One look in the set per
  // folder level of each path, not one per item kept: 50 000 paths take milliseconds.
  const kept = new Set<string>();
  const keep = new Set<string>();
  for (const { p, n } of items) {
    let nested = kept.has(n);
    for (let i = n.indexOf("\\"); !nested && i !== -1; i = n.indexOf("\\", i + 1)) {
      nested = kept.has(n.slice(0, i));
    }
    if (!nested) {
      kept.add(n);
      keep.add(p);
    }
  }
  return paths.filter((p) => keep.has(p));
}

/**
 * What tells a row apart: its path, not its number, which another search (or the same one asked
 * again) may give to another item. A row that is gone has no path and falls back to its number.
 */
export function rowKey(row: {
  driveRoot: string;
  nodeId: number;
  fullPath: string;
  gone: boolean;
}): string {
  return row.gone
    ? `${row.driveRoot}|#${row.nodeId}`
    : `${row.driveRoot}|${row.fullPath.toLowerCase()}`;
}
