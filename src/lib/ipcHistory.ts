// Types and calls of the disk-usage history: they mirror `src-tauri/src/commands/history.rs`.

import { invoke } from "@tauri-apps/api/core";
import type { ScanSnapshot, SnapshotDiff } from "./ipcScanTypes";

/** What to compare the newest snapshot with. `day` is days since 1970-01-01. */
export type HistorySince =
  | { kind: "yesterday" }
  | { kind: "days"; value: number }
  | { kind: "day"; value: number };

export interface HistoryPoint {
  /** Local time of the snapshot, counted as if it were UTC. */
  takenAt: number;
  preClean: boolean;
  usedBytes: number;
  totalBytes: number;
}

export interface HistoryDelta {
  path: string;
  oldBytes: number;
  newBytes: number;
  deltaBytes: number;
  percent: number | null;
  status: "changed" | "added" | "removed";
}

export interface HistoryChanges {
  available: boolean;
  baselineAt: number;
  currentAt: number;
  approximate: boolean;
  usedDeltaBytes: number;
  grown: HistoryDelta[];
  shrunk: HistoryDelta[];
  categories: { key: string; oldBytes: number; newBytes: number }[];
}

export interface HistoryGrowth {
  path: string;
  deltaBytes: number;
}

export const historyApi = {
  overview: (driveRoot: string) => invoke<HistoryPoint[]>("cmd_history_overview", { driveRoot }),
  changes: (driveRoot: string, since: HistorySince, limit = 15) =>
    invoke<HistoryChanges>("cmd_history_changes", { driveRoot, since, limit }),
  growthMap: (driveRoot: string, since: HistorySince) =>
    invoke<HistoryGrowth[]>("cmd_history_growth_map", { driveRoot, since }),
};

/** Folder to open in the treemap, asked by the Changes view. */
let pendingFolder: { root: string; path: string } | null = null;

export function requestExplorerFolder(root: string, path: string) {
  pendingFolder = { root, path };
  window.dispatchEvent(new CustomEvent("scancleaner:page", { detail: "explorer" }));
}

export const peekExplorerFolder = () => pendingFolder;
export const clearExplorerFolder = () => {
  pendingFolder = null;
};

/** The snapshot times are local wall time as UTC: read them back as UTC. */
export function formatSnapshotDate(takenAt: number, locale: string): string {
  return new Date(takenAt * 1000).toLocaleDateString(locale, {
    timeZone: "UTC",
    day: "2-digit",
    month: "short",
    year: "numeric",
  });
}

/** Days since 1970-01-01 of a `YYYY-MM-DD` date, or null. */
export function dayOfDateInput(value: string): number | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value);
  if (!m) return null;
  return Math.floor(Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3])) / 86_400_000);
}

/** Scan snapshots, part of `api` in `ipc.ts`. */
export const snapshotCalls = {
  listSnapshots: (driveRoot: string | null) =>
    invoke<ScanSnapshot[]>("cmd_list_snapshots", { driveRoot }),
  diffSnapshots: (olderId: number, newerId: number) =>
    invoke<SnapshotDiff>("cmd_diff_snapshots", { olderId, newerId }),
};
