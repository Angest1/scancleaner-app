import { AlertTriangle, HardDrive, Plus, RefreshCw } from "lucide-react";
import { useTranslation } from "react-i18next";
import { formatBytes, formatDurationMs } from "../../lib/format";
import type { DriveInfo, ScanProgress, ScanSummary } from "../../lib/ipc";
import { tx } from "../../lib/messages";
import { Badge } from "../ui/Badge";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { Collapse } from "../ui/Collapse";
import { ScanProgressBar } from "../ui/ScanProgressBar";

interface DriveSwitcherCardProps {
  scanSummary: ScanSummary;
  availableDrives: DriveInfo[];
  indexedSet: Set<string>;
  scanningDrive: string | null;
  progress: ScanProgress | null;
  skippedLinks: number;
  onSelectDrive: (rootPath: string) => void;
  onRescanDrive: (rootPath: string) => void;
  onToggleDenied: () => void;
}

export function DriveSwitcherCard({
  scanSummary,
  availableDrives,
  indexedSet,
  scanningDrive,
  progress,
  skippedLinks,
  onSelectDrive,
  onRescanDrive,
  onToggleDenied,
}: DriveSwitcherCardProps) {
  const { t } = useTranslation();
  return (
    <Card className="flex flex-col gap-3">
      <div className="flex items-center justify-between flex-wrap gap-2">
        <div
          className="flex items-center gap-1.5 flex-wrap"
          role="tablist"
          aria-label={t("explorer.drives.available")}
        >
          {availableDrives.map((d) => {
            const key = d.rootPath.toUpperCase();
            const isActive = scanSummary.rootPath.toUpperCase() === key;
            const isIndexed = indexedSet.has(key);
            const isScanning = scanningDrive?.toUpperCase() === key;
            return (
              <button
                key={d.rootPath}
                type="button"
                role="tab"
                aria-selected={isActive}
                disabled={Boolean(scanningDrive) && !isIndexed}
                onClick={() => onSelectDrive(d.rootPath)}
                title={
                  isIndexed
                    ? t("explorer.drives.switchTo", {
                        drive: d.rootPath,
                        used: formatBytes(d.usedBytes),
                      })
                    : t("explorer.drives.indexAndOpen", { drive: d.rootPath })
                }
                className={`inline-flex items-center gap-1.5 h-8 px-3 rounded-full text-[12px] font-medium border cursor-pointer transition-colors duration-140 ${
                  isActive
                    ? "bg-accent text-white border-accent shadow-[0_2px_8px_-2px_rgba(59,110,245,0.35)]"
                    : isIndexed
                      ? "bg-elevated text-fg-primary border-border-default hover:border-accent-border hover:text-accent"
                      : "bg-canvas text-fg-secondary border-dashed border-border-default hover:border-accent-border hover:text-fg-primary"
                }`}
              >
                {isScanning ? (
                  <RefreshCw size={12} className="animate-spin shrink-0" />
                ) : isIndexed ? (
                  <HardDrive size={12} className="shrink-0" />
                ) : (
                  <Plus size={12} className="shrink-0" />
                )}
                <span className="mono">{d.rootPath.replace("\\", "")}</span>
                {d.label && <span className="hidden sm:inline opacity-85">({d.label})</span>}
                {!isIndexed && (
                  <span className="text-[10.5px] opacity-80">{t("explorer.drives.scan")}</span>
                )}
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-2">
          <Button
            size="sm"
            disabled={Boolean(scanningDrive)}
            onClick={() => onRescanDrive(scanSummary.rootPath)}
            title={t("explorer.drives.rescanDrive", { drive: scanSummary.rootPath })}
          >
            <RefreshCw
              size={12}
              className={
                scanningDrive?.toUpperCase() === scanSummary.rootPath.toUpperCase()
                  ? "animate-spin"
                  : ""
              }
            />
            {t("explorer.drives.rescan")}
          </Button>
          {scanSummary.stats.accessDeniedCount > 0 && (
            <Button variant="warning" size="sm" onClick={onToggleDenied}>
              <AlertTriangle size={13} />
              {t("explorer.drives.noAccess", { count: scanSummary.stats.accessDeniedCount })}
            </Button>
          )}
        </div>
      </div>

      <Collapse open={Boolean(scanningDrive)}>
        <ScanProgressBar progress={progress} />
        <div className="mt-1.5 text-[11.5px] text-fg-muted truncate">
          {tx(progress?.phase) || t("drives.starting")}
        </div>
      </Collapse>

      <div className="flex items-center gap-4 flex-wrap text-[13px] tabular pt-2 border-t border-border-subtle">
        <span className="text-[12px] text-fg-muted">
          <span className="mono text-fg-secondary font-medium">{scanSummary.rootPath}</span> (
          {scanSummary.fsType.toUpperCase()})
        </span>
        <span>
          <strong className="mono font-semibold text-fg-primary">
            {formatBytes(scanSummary.stats.totalAllocatedBytes)}
          </strong>{" "}
          <span className="text-fg-secondary">{t("explorer.drives.onDisk")}</span>
        </span>
        <span className="text-fg-secondary">
          {t("explorer.drives.files", { count: scanSummary.stats.totalFiles })}
        </span>
        <span className="text-fg-secondary">
          {t("explorer.drives.dirs", { count: scanSummary.stats.totalDirs })}
        </span>
        <span className="text-fg-secondary">
          {t("explorer.drives.duration")}{" "}
          <span className="mono">{formatDurationMs(scanSummary.stats.durationMs)}</span>
        </span>
        {scanSummary.stats.hardlinksDeduplicated > 0 && (
          <Badge tone="accent">
            {t("explorer.drives.hardlinks", { count: scanSummary.stats.hardlinksDeduplicated })}
          </Badge>
        )}
        {skippedLinks > 0 && (
          <Badge>{t("explorer.drives.skippedLinks", { count: skippedLinks })}</Badge>
        )}
      </div>
    </Card>
  );
}
