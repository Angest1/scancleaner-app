import { Channel, invoke } from "@tauri-apps/api/core";
import type {
  AutostartStatus,
  BackgroundRequest,
  IndexState,
  QuitChoice,
} from "./ipcBackgroundTypes";
import type { CommunityImportSummary, CommunityReport } from "./ipcCommunityTypes";
import type {
  DevCleanerConfig,
  DevCleanupPlan,
  DevCleanupResult,
  DevPreviewItemInput,
  DevScanReport,
  PowercfgAction,
  ProtectedEntry,
  ProtectionResult,
  ProtectionType,
  SystemFilesReport,
} from "./ipcDevTypes";
import type {
  GamingChecklist,
  GamingCleaningReport,
  GamingLimits,
  GamingSettingsReport,
} from "./ipcGamingTypes";
import type {
  CleanProfile,
  CleanupRun,
  PreinstalledApp,
  PreinstalledRemoval,
  ScheduledCatalogRule,
  ScheduledPreview,
  ScheduledState,
} from "./ipcScheduledTypes";
import type {
  SavedSearch,
  SearchQuery,
  SearchRow,
  SearchRowRef,
  SearchSummary,
} from "./ipcSearchTypes";
import type {
  AppSettings,
  DeletionJobStatus,
  DriveProgressItem,
  ElevationStatus,
  FocusSyncResult,
  IndexingServiceStatus,
  SearchHitDto,
  SyncStatusDto,
  TreemapLayoutDto,
  UninstallLeftoverSuggestion,
} from "./ipcTypes";

export type {
  DevBlockedItem,
  DevCandidate,
  DevCleanMethod,
  DevCleanerConfig,
  DevCleanupPlan,
  DevCleanupResult,
  DevExecutionOutcome,
  DevPlannedItem,
  DevPreviewItemInput,
  DevRuleCategory,
  DevRuleKind,
  DevSafetyLevel,
  DevScanReport,
  DockerWslInfo,
  HibernationStatus,
  PowercfgAction,
  ProtectedEntry,
  ProtectionOrigin,
  ProtectionResult,
  ProtectionType,
  SystemFileEntry,
  SystemFilesReport,
} from "./ipcDevTypes";
export type {
  RelativeSpan,
  RelativeUnit,
  SavedSearch,
  SearchKind,
  SearchNameMode,
  SearchQuery,
  SearchRow,
  SearchRowRef,
  SearchSortKey,
  SearchSummary,
  TypeCategoryKey,
} from "./ipcSearchTypes";
export type {
  AppSettings,
  CleanupProgressEvent,
  DeletionJobStatus,
  DriveProgressItem,
  ElevationStatus,
  FocusSyncResult,
  FreedSpaceMeasurement,
  IndexingServiceStatus,
  ScanEngineMode,
  SearchHitDto,
  SyncStatusDto,
  TreemapLayoutDto,
  TreemapLayoutRectDto,
  UninstallLeftoverSuggestion,
} from "./ipcTypes";

import type {
  CategoryBreakdown,
  CleanupCandidatesReport,
  CleanupLogEntry,
  CleanupMode,
  CleanupPlan,
  CleanupResult,
  CleanupTargetInput,
  DriveInfo,
  InstalledApp,
  ScanProgress,
  ScanSnapshot,
  ScanSummary,
  SnapshotDiff,
  TopEntryDto,
  TreemapViewDto,
} from "./ipcScanTypes";

export type {
  BreadcrumbItem,
  CategoryBreakdown,
  CategoryBucket,
  CleanCandidate,
  CleanCategory,
  CleanupCandidatesReport,
  CleanupLogEntry,
  CleanupMode,
  CleanupPlan,
  CleanupResult,
  CleanupTargetInput,
  DriveInfo,
  InstalledApp,
  ScanProgress,
  ScanSnapshot,
  ScanStats,
  ScanSummary,
  SnapshotDiff,
  TopEntryDto,
  TreemapNodeDto,
  TreemapViewDto,
} from "./ipcScanTypes";

export interface StartupContext {
  elevation: ElevationStatus;
  startupDrive: string | null;
  rulesPath: string;
  settings: AppSettings;
  serviceStatus: IndexingServiceStatus;
  windowsAnimationsEnabled: boolean;
  indexState: IndexState;
}

export type StartupBootstrapEvent =
  | { kind: "drives_ready"; drives: DriveInfo[] }
  | {
      kind: "progress";
      globalRatio: number | null;
      phase: string;
      totalFiles: number;
      totalAllocatedBytes: number;
      drives: DriveProgressItem[];
    }
  | {
      kind: "ready";
      warm: boolean;
      partial: boolean;
      hasPreviousIndex: boolean;
      observations: string[];
      summaries: ScanSummary[];
      elapsedMs: number;
    }
  | { kind: "error"; message: string; hasPreviousIndex: boolean };

export const api = {
  getStartupContext: () => invoke<StartupContext>("get_startup_context"),
  showMainWindow: () => invoke<void>("cmd_show_main_window"),
  bootstrapStartup: (onEvent: (e: StartupBootstrapEvent) => void) => {
    const channel = new Channel<StartupBootstrapEvent>();
    channel.onmessage = onEvent;
    return invoke<void>("cmd_bootstrap_startup", { onEvent: channel });
  },
  listDrives: (includeNetwork: boolean) =>
    invoke<DriveInfo[]>("cmd_list_drives", { includeNetwork }),
  listIndexedSummaries: () => invoke<ScanSummary[]>("cmd_list_indexed_summaries"),
  setActiveDrive: (driveRoot: string) => invoke<void>("cmd_set_active_drive", { driveRoot }),
  startScan: (rootPath: string, onProgress: (p: ScanProgress) => void) => {
    const channel = new Channel<ScanProgress>();
    channel.onmessage = onProgress;
    return invoke<ScanSummary>("cmd_start_scan", { rootPath, onProgress: channel });
  },
  cancelScan: () => invoke<void>("cmd_cancel_scan"),
  getTreemapLayout: (
    nodeId: number,
    width: number,
    height: number,
    driveRoot?: string | null,
    minPx = 3,
    maxItems = 140,
  ) =>
    invoke<TreemapLayoutDto>("cmd_get_treemap_layout", {
      driveRoot: driveRoot ?? null,
      nodeId,
      width,
      height,
      minPx,
      maxItems,
    }),
  getTreemapChildren: (nodeId: number, maxItems = 140, driveRoot?: string | null) =>
    invoke<TreemapViewDto>("cmd_get_treemap_children", {
      nodeId,
      maxItems,
      driveRoot: driveRoot ?? null,
    }),
  getTopEntries: (
    scopeNodeId: number | null,
    kind: "files" | "dirs",
    limit = 100,
    driveRoot?: string | null,
  ) =>
    invoke<TopEntryDto[]>("cmd_get_top_entries", {
      scopeNodeId,
      kind,
      limit,
      driveRoot: driveRoot ?? null,
    }),
  searchVolume: (query: string, limit = 100, driveRoot?: string | null) =>
    invoke<SearchHitDto[]>("cmd_search_volume", {
      query,
      limit,
      driveRoot: driveRoot ?? null,
    }),
  searchRun: (query: SearchQuery) => invoke<SearchSummary>("cmd_search_run", { query }),
  searchPage: (searchId: number, offset: number, limit: number) =>
    invoke<SearchRow[]>("cmd_search_page", { searchId, offset, limit }),
  /** The path of the file written, or `null` if the user cancelled the folder dialog. */
  searchRevalidate: (searchId: number, paths: string[]) =>
    invoke<SearchRow[]>("cmd_search_revalidate", { searchId, paths }),
  searchExport: (searchId: number, selection: SearchRowRef[] | null) =>
    invoke<string | null>("cmd_search_export", { searchId, selection }),
  searchSavedList: () => invoke<SavedSearch[]>("cmd_search_saved_list"),
  searchSavedSave: (name: string, query: SearchQuery) =>
    invoke<SavedSearch[]>("cmd_search_saved_save", { name, query }),
  searchSavedDelete: (id: string) => invoke<SavedSearch[]>("cmd_search_saved_delete", { id }),
  getCategoryBreakdown: (driveRoot?: string | null) =>
    invoke<CategoryBreakdown>("cmd_get_category_breakdown", { driveRoot: driveRoot ?? null }),
  reloadRules: (driveRoot?: string | null) =>
    invoke<CategoryBreakdown>("cmd_reload_rules", { driveRoot: driveRoot ?? null }),
  getAccessDenied: (limit = 200, driveRoot?: string | null) =>
    invoke<string[]>("cmd_get_access_denied", { limit, driveRoot: driveRoot ?? null }),
  openInExplorer: (path: string) => invoke<void>("cmd_open_in_explorer", { path }),
  listInstalledApps: (forceRefresh = false) =>
    invoke<InstalledApp[]>("cmd_list_installed_apps", { forceRefresh }),
  uninstallApp: (
    source: "win32" | "store_msix",
    uninstallString: string | null,
    meta?: { appId?: string; appName?: string; installLocation?: string | null },
  ) =>
    invoke<string>("cmd_uninstall_app", {
      source,
      uninstallString,
      appId: meta?.appId ?? null,
      appName: meta?.appName ?? null,
      installLocation: meta?.installLocation ?? null,
    }),
  getUninstallLeftovers: () => invoke<UninstallLeftoverSuggestion[]>("cmd_get_uninstall_leftovers"),
  openWindowsAppsSettings: () => invoke<void>("cmd_open_windows_apps_settings"),
  discoverCleanupCandidates: (minLargeMb: number, minAgeDays: number) =>
    invoke<CleanupCandidatesReport>("cmd_discover_cleanup_candidates", {
      minLargeMb,
      minAgeDays,
    }),
  previewCleanup: (targets: CleanupTargetInput[], mode: CleanupMode) =>
    invoke<CleanupPlan>("cmd_preview_cleanup", { request: { targets, mode } }),
  executeCleanup: (planId: string, confirmedPermanent: boolean) =>
    invoke<CleanupResult>("cmd_execute_cleanup", { planId, confirmedPermanent }),
  deletionJobsStatus: () => invoke<DeletionJobStatus[]>("cmd_deletion_jobs_status"),
  cancelDeletionJob: (jobId: string) => invoke<boolean>("cmd_cancel_deletion_job", { jobId }),
  relaunchAsAdmin: (activeDrive: string | null) =>
    invoke<void>("cmd_relaunch_as_admin", { activeDrive }),
  listSnapshots: (driveRoot: string | null) =>
    invoke<ScanSnapshot[]>("cmd_list_snapshots", { driveRoot }),
  diffSnapshots: (olderId: number, newerId: number) =>
    invoke<SnapshotDiff>("cmd_diff_snapshots", { olderId, newerId }),
  listCleanupLogs: (limit = 200) => invoke<CleanupLogEntry[]>("cmd_list_cleanup_logs", { limit }),
  devGetConfig: () => invoke<DevCleanerConfig>("cmd_dev_get_config"),
  devSaveConfig: (config: DevCleanerConfig) =>
    invoke<DevCleanerConfig>("cmd_dev_save_config", { config }),
  devPickProjectRoot: () => invoke<string | null>("cmd_dev_pick_project_root"),
  devScan: (config?: DevCleanerConfig) =>
    invoke<DevScanReport>("cmd_dev_scan", { config: config ?? null }),
  devPreview: (items: DevPreviewItemInput[]) =>
    invoke<DevCleanupPlan>("cmd_dev_preview", { request: { items } }),
  devExecute: (planId: string) => invoke<DevCleanupResult>("cmd_dev_execute", { planId }),
  protectionList: () => invoke<ProtectedEntry[]>("cmd_protection_list"),
  protectionAdd: (
    patron: string,
    tipo: ProtectionType,
    motivo: string,
    todasLasUnidades: boolean,
  ) =>
    invoke<ProtectedEntry[]>("cmd_protection_add", {
      patron,
      tipo,
      motivo,
      todasLasUnidades,
    }),
  protectionRemove: (id: string) => invoke<ProtectedEntry[]>("cmd_protection_remove", { id }),
  protectionCheck: (path: string) => invoke<ProtectionResult>("cmd_protection_check", { path }),
  protectionPreviewMatches: (patron: string, tipo: ProtectionType, todasLasUnidades: boolean) =>
    invoke<number>("cmd_protection_preview_matches", {
      patron,
      tipo,
      todasLasUnidades,
    }),
  pickFile: () => invoke<string | null>("cmd_pick_file"),
  systemFilesReport: (driveRoot: string | null) =>
    invoke<SystemFilesReport>("cmd_system_files_report", { driveRoot }),
  openVirtualMemory: () => invoke<string>("cmd_open_virtual_memory"),
  openPowerOptions: () => invoke<void>("cmd_open_power_options"),
  runPowercfgElevated: (action: PowercfgAction) =>
    invoke<string>("cmd_run_powercfg_elevated", { action }),
  /** The language in use, once the choice of the user is applied. */
  getLanguage: () => invoke<string>("cmd_get_language"),
  getAppSettings: () => invoke<AppSettings>("cmd_get_app_settings"),
  saveAppSettings: (settings: AppSettings) =>
    invoke<AppSettings>("cmd_save_app_settings", { settings }),
  serviceStatus: () => invoke<IndexingServiceStatus>("cmd_service_status"),
  serviceInstall: () => invoke<IndexingServiceStatus>("cmd_service_install"),
  serviceUninstall: () => invoke<IndexingServiceStatus>("cmd_service_uninstall"),
  syncStatus: () => invoke<SyncStatusDto>("cmd_sync_status"),
  reconcilePaths: (volume: string, paths: string[]) =>
    invoke<void>("cmd_reconcile_paths", { volume, paths }),
  triggerFocusSync: () => invoke<FocusSyncResult>("cmd_trigger_focus_sync"),
  resolveValidNode: (fullPath: string, driveRoot?: string | null) =>
    invoke<[number, boolean, string]>("cmd_resolve_valid_node", {
      fullPath,
      driveRoot: driveRoot ?? null,
    }),
  listDiagnosticLogs: (limit = 300) => invoke<string[]>("cmd_list_diagnostic_logs", { limit }),
  openLogsFolder: () => invoke<void>("cmd_open_logs_folder"),
  scheduledState: () => invoke<ScheduledState>("cmd_scheduled_state"),
  scheduledCatalog: () => invoke<ScheduledCatalogRule[]>("cmd_scheduled_catalog"),
  scheduledDefaultProfile: () => invoke<CleanProfile>("cmd_scheduled_default_profile"),
  scheduledPreview: (profile: CleanProfile) =>
    invoke<ScheduledPreview>("cmd_scheduled_preview", { profile }),
  scheduledEnable: (profile: CleanProfile) => invoke<void>("cmd_scheduled_enable", { profile }),
  scheduledDisable: () => invoke<void>("cmd_scheduled_disable"),
  scheduledSaveProfile: (profile: CleanProfile) =>
    invoke<void>("cmd_scheduled_save_profile", { profile }),
  scheduledDeleteProfile: (profileId: string) =>
    invoke<void>("cmd_scheduled_delete_profile", { profileId }),
  scheduledSetPaused: (profileId: string, paused: boolean) =>
    invoke<void>("cmd_scheduled_set_paused", { profileId, paused }),
  scheduledRunNow: (profileId: string) => invoke<string>("cmd_scheduled_run_now", { profileId }),
  scheduledSetPromotion: (
    profileId: string,
    ruleId: string,
    promoted: boolean,
    confirmed: boolean,
  ) => invoke<void>("cmd_scheduled_set_promotion", { profileId, ruleId, promoted, confirmed }),
  scheduledSetElevated: (profileId: string, enabled: boolean) =>
    invoke<void>("cmd_scheduled_set_elevated", { profileId, enabled }),
  cleanupHistory: () => invoke<CleanupRun[]>("cmd_cleanup_history"),
  takePendingRun: () => invoke<string | null>("cmd_take_pending_run"),
  openStorageSense: () => invoke<void>("cmd_open_storage_sense"),
  preinstalledList: () => invoke<PreinstalledApp[]>("cmd_preinstalled_list"),
  preinstalledRemove: (fullNames: string[]) =>
    invoke<PreinstalledRemoval[]>("cmd_preinstalled_remove", { fullNames }),
  createRestorePoint: () => invoke<void>("cmd_create_restore_point"),
  backgroundTakeRequest: () => invoke<BackgroundRequest>("cmd_background_take_request"),
  backgroundCloseChoice: (toTray: boolean, remember: boolean) =>
    invoke<void>("cmd_background_close_choice", { toTray, remember }),
  backgroundQuitChoice: (choice: QuitChoice) =>
    invoke<void>("cmd_background_quit_choice", { choice }),
  backgroundQuickClean: () => invoke<void>("cmd_background_quick_clean"),
  backgroundWaitIndex: () => invoke<IndexState>("cmd_background_wait_index"),
  autostartStatus: () => invoke<AutostartStatus>("cmd_autostart_status"),
  openStartupApps: () => invoke<void>("cmd_open_startup_apps"),
  openStore: (familyName: string) => invoke<void>("cmd_open_store", { familyName }),
  communityScan: () => invoke<CommunityReport>("cmd_community_scan"),
  communityImportWinapp2: () =>
    invoke<CommunityImportSummary | null>("cmd_community_import_winapp2"),
  communityClearImport: () => invoke<void>("cmd_community_clear_import"),
  communityPreview: (ids: string[]) => invoke<DevCleanupPlan>("cmd_community_preview", { ids }),
  communityExecute: (planId: string) =>
    invoke<DevCleanupResult>("cmd_community_execute", { planId }),
  gamingCleaning: () => invoke<GamingCleaningReport>("cmd_gaming_cleaning"),
  gamingPreview: (ids: string[]) => invoke<DevCleanupPlan>("cmd_gaming_preview", { ids }),
  gamingExecute: (planId: string) => invoke<DevCleanupResult>("cmd_gaming_execute", { planId }),
  gamingSettings: () => invoke<GamingSettingsReport>("cmd_gaming_settings"),
  gamingLimits: () => invoke<GamingLimits>("cmd_gaming_limits"),
  gamingChecklist: () => invoke<GamingChecklist>("cmd_gaming_checklist"),
  gamingMark: (step: string, done: boolean) =>
    invoke<GamingChecklist>("cmd_gaming_checklist_mark", { step, done }),
  gamingReset: () => invoke<GamingChecklist>("cmd_gaming_checklist_reset"),
  gamingExport: () => invoke<string | null>("cmd_gaming_checklist_export"),
  gamingSetUnplayedDays: (days: number) => invoke<void>("cmd_gaming_set_unplayed_days", { days }),
  gamingOpen: (item: string, index: number) => invoke<void>("cmd_gaming_open", { item, index }),
  gamingOpenSource: (url: string) => invoke<void>("cmd_gaming_open_source", { url }),
};
