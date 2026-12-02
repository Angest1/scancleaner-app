// Types and calls of the duplicate finder: they mirror `src-tauri/src/commands/duplicates.rs`.

import { invoke } from "@tauri-apps/api/core";
import type { CleanupMode, CleanupPlan, CleanupResult } from "./ipc";

export interface DuplicateMember {
  path: string;
  drive: string;
  modifiedTs: number;
  links: number;
}

export interface DuplicateGroup {
  id: number;
  size: number;
  wasted: number;
  members: DuplicateMember[];
}

export interface DuplicateResult {
  scanId: number;
  cancelled: boolean;
  totalGroups: number;
  totalWasted: number;
  unreadable: number;
  groups: DuplicateGroup[];
}

export interface DuplicateProgress {
  stage: "partial" | "full";
  done: number;
  total: number;
  current: string;
}

export interface DuplicateSelection {
  groupId: number;
  paths: string[];
}

export type HardlinkPlan = Pick<CleanupPlan, "planId" | "items" | "blockedItems" | "totalBytes">;

export const duplicatesApi = {
  scan: (roots: string[], minBytes: number) =>
    invoke<DuplicateResult>("cmd_duplicates_scan", { request: { roots, minBytes } }),
  cancel: () => invoke<void>("cmd_duplicates_cancel"),
  result: (scanId: number) => invoke<DuplicateResult>("cmd_duplicates_result", { scanId }),
  /** The path of the file written, or `null` if the user cancelled the folder dialog. */
  exportCsv: (scanId: number) => invoke<string | null>("cmd_duplicates_export", { scanId }),
  preview: (scanId: number, selection: DuplicateSelection[], mode: CleanupMode) =>
    invoke<CleanupPlan>("cmd_duplicates_preview", { scanId, selection, mode }),
  execute: (planId: string, confirmedPermanent: boolean) =>
    invoke<CleanupResult>("cmd_duplicates_execute", { planId, confirmedPermanent }),
  hardlinkPreview: (scanId: number, selection: DuplicateSelection[]) =>
    invoke<HardlinkPlan>("cmd_duplicates_hardlink_preview", { scanId, selection }),
  hardlinkExecute: (planId: string, confirmed: boolean) =>
    invoke<CleanupResult>("cmd_duplicates_hardlink_execute", { planId, confirmed }),
};
