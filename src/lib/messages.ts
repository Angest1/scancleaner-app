import { formatBytes } from "./format";
import i18n from "./i18n";

const MESSAGE = /\[\[([A-Za-z0-9._-]+)(?:\|(.*?))?\]\]/gs;
/** Marks the numbers and sizes that the engine leaves for the reader to format. */
const TYPED = "\u0001";
const MAX_DEPTH = 4;

function decodeValue(value: string): string {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
}

function readValue(raw: string, depth: number): string | number {
  const value = decodeValue(raw);
  if (!value.startsWith(TYPED)) return depth < MAX_DEPTH ? resolve(value, depth + 1) : value;
  const n = Number(value.slice(2));
  return value[1] === "b" ? formatBytes(n) : n;
}

function resolve(input: string, depth: number): string {
  return input.replace(MESSAGE, (whole, key: string, raw?: string) => {
    const vars: Record<string, string | number> = {};
    for (const pair of raw?.split("&") ?? []) {
      const at = pair.indexOf("=");
      if (at > 0) vars[pair.slice(0, at)] = readValue(pair.slice(at + 1), depth);
    }
    if (typeof vars.count === "string") vars.count = Number(vars.count) || 0;
    return i18n.exists(key, vars) ? i18n.t(key, vars) : whole;
  });
}

/**
 * Translates what the engine sends. Its texts travel as `[[key|name=value]]`
 * (`src-tauri/src/i18n/message.rs`); anything else is returned as it is.
 */
export function tx(message: unknown): string {
  return resolve(String(message ?? ""), 0);
}
