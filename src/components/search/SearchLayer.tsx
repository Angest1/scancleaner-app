import type { useGlobalCleanupModal } from "../../hooks/useGlobalCleanupModal";
import { useSearchLayer } from "../../hooks/useSearchLayer";
import type { useStartupBootstrap } from "../../hooks/useStartupBootstrap";
import { SearchHost } from "./SearchHost";

/**
 * Connects the search to what the app already has: the drives, the settings and the cleanup.
 * `openSearch` is for the buttons that open it; `element` goes once in the tree of the app.
 */
export function useGlobalSearch(
  boot: ReturnType<typeof useStartupBootstrap>,
  cleanup: ReturnType<typeof useGlobalCleanupModal>,
  syncRevision: number,
  onToast: (message: string) => void,
) {
  const layer = useSearchLayer(boot.homeMounted);
  const element = (
    <SearchHost
      open={layer.open}
      focusSignal={layer.focusSignal}
      coveredByCleanup={cleanup.activePlan !== null}
      syncRevision={syncRevision}
      drives={boot.summaries.map((s) => s.rootPath)}
      savedSearches={boot.settings.savedSearches ?? []}
      onSavedChange={(savedSearches) => boot.setSettings({ ...boot.settings, savedSearches })}
      onClose={layer.closeSearch}
      onDelete={(targets) => cleanup.openCleanupPreview(targets, "recycle_bin")}
      onToast={onToast}
    />
  );
  return { openSearch: layer.openSearch, element };
}
