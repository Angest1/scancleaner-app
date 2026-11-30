import { AlertTriangle, CheckCircle2, RefreshCw } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { SyncStatusDto } from "../lib/ipcTypes";
import { tx } from "../lib/messages";

interface SyncStatusPillProps {
  status: SyncStatusDto;
  onManualSync: () => void;
  iconOnly?: boolean;
  className?: string;
}

/**
 * Unified 32px (`h-8 rounded-[9px]`) auto-sync status control shared between
 * AppHeader and AppSidebar for consistent height, radius, and tactile feedback.
 */
export function SyncStatusPill({
  status,
  onManualSync,
  iconOnly = false,
  className = "",
}: SyncStatusPillProps) {
  const { t } = useTranslation();
  const hasObs = status.observations.length > 0;
  const isBusy = status.syncing;

  const title = hasObs
    ? tx(status.observations[status.observations.length - 1])
    : isBusy && status.lastOrigin === "scheduledclean"
      ? t("sync.scheduledRunning")
      : isBusy
        ? t("sync.applying")
        : t("sync.ready");

  const toneClass = hasObs
    ? "bg-warning-soft text-warning-text border-warning-border"
    : isBusy
      ? "bg-accent-soft text-accent border-accent-border"
      : "bg-elevated/85 text-fg-secondary border-border-default hover:text-fg-primary hover:border-border-strong";

  return (
    <button
      type="button"
      onClick={onManualSync}
      disabled={isBusy}
      title={title}
      aria-label={isBusy ? t("sync.syncingIndex") : t("sync.syncNow")}
      className={`inline-flex items-center justify-center gap-1.5 h-8 2xl:h-[38px] ${
        iconOnly ? "w-8 2xl:w-[38px] px-0" : "px-2.5"
      } rounded-[9px] text-[12px] 2xl:text-[13px] font-medium border transition-[background-color,color,border-color,transform] duration-140 active:scale-[0.97] ${
        isBusy ? "cursor-wait opacity-85" : "cursor-pointer"
      } ${toneClass} ${className}`}
    >
      {isBusy ? (
        <RefreshCw size={13} className="animate-spin shrink-0 2xl:size-4" aria-hidden="true" />
      ) : hasObs ? (
        <AlertTriangle size={13} className="shrink-0 2xl:size-4" aria-hidden="true" />
      ) : (
        <CheckCircle2 size={13} className="text-success shrink-0 2xl:size-4" aria-hidden="true" />
      )}
      {!iconOnly && (
        <span className="truncate">
          {isBusy ? t("sync.syncing") : hasObs ? t("sync.observation") : t("sync.upToDate")}
        </span>
      )}
    </button>
  );
}
