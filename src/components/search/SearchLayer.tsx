import type { useGlobalCleanupModal } from "../../hooks/useGlobalCleanupModal";
import type { useSearchLayer } from "../../hooks/useSearchLayer";
import type { useStartupBootstrap } from "../../hooks/useStartupBootstrap";
import { SearchHost } from "./SearchHost";

interface SearchLayerProps {
  layer: ReturnType<typeof useSearchLayer>;
  boot: ReturnType<typeof useStartupBootstrap>;
  cleanup: ReturnType<typeof useGlobalCleanupModal>;
  syncRevision: number;
  onToast: (message: string) => void;
}

/** Connects the search to what the app already has: the drives, the settings and the cleanup. */
export function SearchLayer({ layer, boot, cleanup, syncRevision, onToast }: SearchLayerProps) {
  return (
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
}
