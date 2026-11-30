import type { CleanCategory } from "../../lib/ipc";

export const CATEGORY_ORDER: CleanCategory[] = [
  "user_temp",
  "system_temp",
  "browser_cache",
  "dev_artifact",
  "large_old_file",
  "recycle_bin",
];

export const CATEGORY_META: Record<CleanCategory, { label: string; color: string }> = {
  user_temp: { label: "cleaner.group.userTemp", color: "#3b82f6" },
  system_temp: { label: "cleaner.group.systemTemp", color: "#f59e0b" },
  recycle_bin: { label: "categories.origin.recycleBin", color: "#ef4444" },
  browser_cache: { label: "categories.origin.browserCache", color: "#8b5cf6" },
  dev_artifact: { label: "categories.origin.devArtifact", color: "#10b981" },
  large_old_file: { label: "cleaner.group.large", color: "#06b6d4" },
};
