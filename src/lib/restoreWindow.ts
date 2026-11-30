import { type DriveInfo, type ScanSummary, api } from "./ipc";
import type { IndexState } from "./ipcBackgroundTypes";

/**
 * Content of a window that opens while the index is already in memory. `null` if there is none
 * after all: the caller then loads it as usual.
 */
export async function restoreFromMemory(
  state: IndexState,
  onWait: () => void,
): Promise<{ drives: DriveInfo[]; summaries: ScanSummary[] } | null> {
  if (state === "none") return null;
  if (state === "loading") {
    onWait();
    if ((await api.backgroundWaitIndex()) !== "ready") return null;
  }
  const [drives, summaries] = await Promise.all([
    api.listDrives(false),
    api.listIndexedSummaries(),
  ]);
  return summaries.length > 0 ? { drives, summaries } : null;
}
