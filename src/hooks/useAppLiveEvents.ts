import { listen } from "@tauri-apps/api/event";
import { useEffect } from "react";
import { type DeletionJobStatus, type SyncStatusDto, api } from "../lib/ipc";

interface UseAppLiveEventsOptions {
  includeNetwork: boolean;
  fetchDrives: (withNet: boolean) => void;
  refreshSummaries: () => void;
  setSyncRevision: React.Dispatch<React.SetStateAction<number>>;
  setSyncStatus: React.Dispatch<React.SetStateAction<SyncStatusDto>>;
  setBgJobs: React.Dispatch<React.SetStateAction<DeletionJobStatus[]>>;
  showToast: (msg: string) => void;
  onOpenCleanupRun: (runId: string) => void;
}

export function useAppLiveEvents({
  includeNetwork,
  fetchDrives,
  refreshSummaries,
  setSyncRevision,
  setSyncStatus,
  setBgJobs,
  showToast,
  onOpenCleanupRun,
}: UseAppLiveEventsOptions) {
  useEffect(() => {
    const unsubs: (() => void)[] = [];
    const register = async () => {
      try {
        unsubs.push(
          await listen("sync-updated", () => {
            setSyncRevision((r) => r + 1);
            refreshSummaries();
            fetchDrives(includeNetwork);
          }),
        );
        unsubs.push(
          await listen<SyncStatusDto>("sync-status-changed", (ev) => {
            if (ev.payload) setSyncStatus(ev.payload);
          }),
        );
        unsubs.push(
          await listen("drives-changed", () => {
            fetchDrives(includeNetwork);
            refreshSummaries();
            setSyncRevision((r) => r + 1);
          }),
        );
        unsubs.push(
          await listen("apps-updated", () => {
            setSyncRevision((r) => r + 1);
            showToast("Desinstalación detectada: inventario de aplicaciones actualizado.");
          }),
        );
        unsubs.push(
          await listen<DeletionJobStatus>("deletion-job-updated", (ev) => {
            if (!ev.payload) return;
            setBgJobs((prev) => {
              const filtered = prev.filter((j) => j.jobId !== ev.payload.jobId);
              if (ev.payload.phase === "completed") return filtered;
              return [...filtered, ev.payload];
            });
          }),
        );
        unsubs.push(
          await listen("open-cleanup-run", () => {
            api
              .takePendingRun()
              .then((id) => id && onOpenCleanupRun(id))
              .catch(() => {});
          }),
        );
        unsubs.push(
          await listen("scheduled-run-finished", () => {
            showToast("Limpieza programada terminada. Revisa el historial.");
          }),
        );
        unsubs.push(
          await listen("window-focused", () => {
            api
              .triggerFocusSync()
              .then((res) => {
                if (res.systemFileNotice) showToast(res.systemFileNotice);
              })
              .catch(() => {});
          }),
        );
        // The window may open while the app is already working.
        setSyncStatus(await api.syncStatus());
        setBgJobs(await api.deletionJobsStatus());
        // A toast may have opened the app before this listener existed.
        const pending = await api.takePendingRun();
        if (pending) onOpenCleanupRun(pending);
      } catch {
        // Non-Tauri browser preview
      }
    };
    void register();
    return () => {
      for (const fn of unsubs) fn();
    };
  }, [
    fetchDrives,
    includeNetwork,
    onOpenCleanupRun,
    refreshSummaries,
    setBgJobs,
    setSyncRevision,
    setSyncStatus,
    showToast,
  ]);
}
