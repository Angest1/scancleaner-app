import type { AppSettings } from "./ipcTypes";

/** Until the stored settings arrive. */
export const DEFAULT_SETTINGS: AppSettings = {
  language: "system",
  skipStartupAnimation: false,
  includeAds: false,
  startWithWindowsTray: false,
  uninstallWatchTimeoutMins: 10,
  driftThresholdPercent: 1.0,
  driftThresholdGb: 1,
  closeAction: "ask",
  minimizeToTray: false,
  keepIndexInBackground: true,
  lowSpace: { general: { enabled: true, percent: 10, gb: 20 }, drives: {} },
  savedSearches: [],
  history: { thresholdMb: 100, maxDepth: 6, dailyDays: 30, weeklyMonths: 6 },
  explorerMenu: null,
};
