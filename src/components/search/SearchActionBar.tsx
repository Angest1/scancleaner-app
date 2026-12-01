import { FolderOpen, ShieldPlus, Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { formatBytes } from "../../lib/format";
import type { ExportSource } from "../../lib/ipcExport";
import { Button } from "../ui/Button";
import { ExportButtons } from "../ui/ExportButtons";

interface SearchActionBarProps {
  count: number;
  bytes: number;
  protectedCount: number;
  busy: boolean;
  onOpenLocation: () => void;
  onProtect: () => void;
  onDelete: () => void;
  exportSource: ExportSource | null;
  onMessage: (message: string) => void;
  onClear: () => void;
}

/** What can be done with the ticked rows. Protected paths are never part of the delete. */
export function SearchActionBar({
  count,
  bytes,
  protectedCount,
  busy,
  onOpenLocation,
  onProtect,
  onDelete,
  exportSource,
  onMessage,
  onClear,
}: SearchActionBarProps) {
  const { t } = useTranslation();
  const deletable = count - protectedCount;
  return (
    <div className="flex items-center justify-between gap-3 flex-wrap rounded-[12px] bg-tile border border-accent-border px-3.5 py-2.5">
      <div className="text-[12.5px] text-fg-secondary" aria-live="polite">
        <strong className="text-fg-primary mono">
          {t("search.selected", { count, size: formatBytes(bytes) })}
        </strong>
        {protectedCount > 0 && (
          <span className="ml-2 text-warning-text">
            {t("search.protectedSkipped", { count: protectedCount })}
          </span>
        )}
      </div>
      <div className="flex items-center gap-1.5 flex-wrap">
        <Button size="sm" disabled={busy || count !== 1} onClick={onOpenLocation}>
          <FolderOpen size={13} />
          {t("search.action.openLocation")}
        </Button>
        <Button size="sm" disabled={busy || deletable === 0} onClick={onProtect}>
          <ShieldPlus size={13} className="text-accent" />
          {t("search.action.protect")}
        </Button>
        <ExportButtons selection source={exportSource} disabled={busy} onMessage={onMessage} />
        <Button size="sm" variant="danger" disabled={busy || deletable === 0} onClick={onDelete}>
          <Trash2 size={13} />
          {t("search.action.delete", { count: deletable })}
        </Button>
        <Button size="sm" variant="ghost" onClick={onClear}>
          {t("common.deselectAll")}
        </Button>
      </div>
    </div>
  );
}
