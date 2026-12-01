// Calls of the community cleaners: they mirror `src-tauri/src/commands/community.rs`.

import { invoke } from "@tauri-apps/api/core";
import type { CommunityImportSummary, CommunityReport } from "./ipcCommunityTypes";
import type { DevCleanupPlan, DevCleanupResult } from "./ipcDevTypes";

export const communityApi = {
  scan: () => invoke<CommunityReport>("cmd_community_scan"),
  importWinapp2: () => invoke<CommunityImportSummary | null>("cmd_community_import_winapp2"),
  clearImport: () => invoke<void>("cmd_community_clear_import"),
  preview: (ids: string[]) => invoke<DevCleanupPlan>("cmd_community_preview", { ids }),
  execute: (planId: string) => invoke<DevCleanupResult>("cmd_community_execute", { planId }),
};
