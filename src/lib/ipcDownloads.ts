// Types and calls of the old downloads finder: they mirror `src-tauri/src/commands/downloads.rs`.

import { invoke } from "@tauri-apps/api/core";
import type { CleanupMode, CleanupPlan, CleanupResult } from "./ipc";
import type { DevSafetyLevel } from "./ipcDevTypes";

export type DownloadGroup = "installer" | "disk_image" | "archive" | "incomplete";
export type DownloadNotice = "unresolved" | "unsafe" | "not_indexed";

export interface DownloadItem {
  path: string;
  group: DownloadGroup;
  level: DevSafetyLevel;
  size: number;
  modifiedTs: number;
  /** The product of the installer is listed as installed. Only a label. */
  installed: boolean;
  /** A folder with the name of the archive is next to it. Only a label. */
  extracted: boolean;
  /** `false` for an unfinished download whose browser is open now. */
  deletable: boolean;
}

export interface DownloadsResult {
  scanId: number;
  total: number;
  minAgeDays: number;
  notice: DownloadNotice | null;
  items: DownloadItem[];
}

export const downloadsApi = {
  /** `minAgeDays`: days since the last write, or `null` for the default (30). */
  scan: (minAgeDays: number | null) =>
    invoke<DownloadsResult>("cmd_downloads_scan", { request: { minAgeDays } }),
  preview: (scanId: number, paths: string[], mode: CleanupMode) =>
    invoke<CleanupPlan>("cmd_downloads_preview", { scanId, paths, mode }),
  execute: (planId: string, confirmedPermanent: boolean) =>
    invoke<CleanupResult>("cmd_downloads_execute", { planId, confirmedPermanent }),
};
