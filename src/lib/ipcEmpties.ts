// Types and calls of the empty folders, empty files and broken links finder: they mirror
// `src-tauri/src/commands/empties.rs`.

import { invoke } from "@tauri-apps/api/core";
import type { CleanupMode, CleanupPlan, CleanupResult } from "./ipc";

export type EmptyKind = "folder" | "file" | "link" | "shortcut";
export type EmptyState = "empty" | "broken" | "unavailable";

export interface EmptyItem {
  path: string;
  kind: EmptyKind;
  state: EmptyState;
  target: string | null;
  /** `false` when it is only listed: its target is not available or it is a symbolic link. */
  deletable: boolean;
  modifiedTs: number;
}

export interface EmptiesResult {
  scanId: number;
  total: number;
  markers: string[];
  skippedRoots: string[];
  items: EmptyItem[];
}

export const emptiesApi = {
  /** `markers`: names of files that are empty on purpose, or `null` for the default list. */
  scan: (markers: string[] | null) =>
    invoke<EmptiesResult>("cmd_empties_scan", { request: { markers } }),
  preview: (scanId: number, paths: string[], mode: CleanupMode) =>
    invoke<CleanupPlan>("cmd_empties_preview", { scanId, paths, mode }),
  execute: (planId: string, confirmedPermanent: boolean) =>
    invoke<CleanupResult>("cmd_empties_execute", { planId, confirmedPermanent }),
};
