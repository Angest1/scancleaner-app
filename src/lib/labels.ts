import { t } from "./i18n";
import { tx } from "./messages";

/** Codes that the engine writes in its results and in the log. */
const STATUS: Record<string, string> = {
  deleted: "labels.status.deleted",
  deleted_permanent: "labels.status.deletedPermanent",
  recycled: "labels.status.recycled",
  completed: "labels.status.completed",
  linked: "labels.status.linked",
  failed: "labels.status.failed",
  blocked: "labels.status.blocked",
  skipped: "labels.status.skipped",
};

const MODE: Record<string, string> = {
  recyclebin: "labels.mode.recycleBin",
  recycle_bin: "labels.mode.recycleBin",
  papelera: "labels.mode.recycleBin",
  permanent: "labels.mode.permanent",
  "borrado-permanente": "labels.mode.permanent",
  empty_recycle_bin: "labels.mode.emptyRecycleBin",
  "comando-oficial": "labels.mode.officialCommand",
  regla: "labels.mode.rule",
  hardlink: "labels.mode.hardlink",
};

const LOG_CATEGORY: Record<string, string> = {
  user_temp: "cleaner.group.userTemp",
  system_temp: "cleaner.group.systemTemp",
  recycle_bin: "categories.origin.recycleBin",
  browser_cache: "categories.origin.browserCache",
  dev_artifact: "categories.origin.devArtifact",
  large_old_file: "cleaner.group.large",
  cleanup: "labels.log.cleanup",
  duplicate: "labels.log.duplicate",
  duplicate_hardlink: "labels.log.duplicate",
};

const RULE_CATEGORY: Record<string, string> = {
  sistema: "categories.rule.sistema",
};

/** An unknown code is shown as it is. */
function label(codes: Record<string, string>, code: string): string {
  const key = codes[code.toLowerCase()];
  return key ? t(key) : tx(code);
}

export const statusLabel = (code: string) => label(STATUS, code);
export const modeLabel = (code: string) => label(MODE, code);
/** Every other category is a product name. */
export const categoryLabel = (code: string) => label(RULE_CATEGORY, code);

export function logCategoryLabel(code: string): string {
  return code.startsWith("dev:")
    ? t("labels.log.dev", { category: categoryLabel(code.slice(4)) })
    : label(LOG_CATEGORY, code);
}
