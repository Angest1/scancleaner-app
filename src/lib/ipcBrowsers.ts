// Calls of the browser cache cleaner: they mirror `src-tauri/src/commands/browsers.rs`.

import { invoke } from "@tauri-apps/api/core";
import type { DevCandidate, DevCleanupPlan, DevCleanupResult } from "./ipcDevTypes";

export interface BrowsersReport {
  candidates: DevCandidate[];
  /** Messages (`[[key|vars]]`): profile files that could not be read. */
  warnings: string[];
  waiting: number;
}

export const browsersApi = {
  scan: () => invoke<BrowsersReport>("cmd_browsers_scan"),
  preview: (ids: string[]) => invoke<DevCleanupPlan>("cmd_browsers_preview", { ids }),
  execute: (planId: string) => invoke<DevCleanupResult>("cmd_browsers_execute", { planId }),
};
