import { FolderOpen, GitCompare, History, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { HorizontalBarChart } from "../components/charts/HorizontalBarChart";
import { CleanupLogsTable } from "../components/history/CleanupLogsTable";
import { CleanupRunsPanel } from "../components/history/CleanupRunsPanel";
import { HistoryAnalyticsBento } from "../components/history/HistoryAnalyticsBento";
import { InlineActivityBanner } from "../components/ui/ActionMotion";
import { Badge } from "../components/ui/Badge";
import { Button } from "../components/ui/Button";
import { Card } from "../components/ui/Card";
import { Collapse } from "../components/ui/Collapse";
import { EmptyState } from "../components/ui/Feedback";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { DensityToggle, type TableDensity } from "../components/ui/TableToolbar";
import { useEntrance } from "../hooks/useEntrance";
import { formatBytes, formatSeconds, formatTimestamp } from "../lib/format";
import { formatNumber } from "../lib/i18n";
import { type CleanupLogEntry, type ScanSnapshot, type SnapshotDiff, api } from "../lib/ipc";
import type { CleanupRun } from "../lib/ipcScheduledTypes";
import { logCategoryLabel } from "../lib/labels";
import { tx } from "../lib/messages";

type HistoryTab = "snapshots" | "runs" | "logs" | "diagnostics";

interface HistoryViewProps {
  openRunId?: string | null; // Run a notification asked to open.
  onReview: () => void;
}

export function HistoryView({ openRunId = null, onReview }: HistoryViewProps) {
  const { t, i18n } = useTranslation();
  const [tab, setTab] = useState<HistoryTab>(openRunId ? "runs" : "snapshots");
  const [runs, setRuns] = useState<CleanupRun[]>([]);
  const [snapshots, setSnapshots] = useState<ScanSnapshot[]>([]);
  const [logs, setLogs] = useState<CleanupLogEntry[]>([]);
  const [diagLines, setDiagLines] = useState<string[]>([]);
  const [loading, setLoading] = useState(false);
  const [olderId, setOlderId] = useState<number | null>(null);
  const [newerId, setNewerId] = useState<number | null>(null);
  const [diff, setDiff] = useState<SnapshotDiff | null>(null);
  const [density, setDensity] = useState<TableDensity>("comfortable");
  const loadedTabsRef = useRef<Set<HistoryTab>>(new Set());

  const loadTab = useCallback((target: HistoryTab, force = false) => {
    if (!force && loadedTabsRef.current.has(target)) return;
    setLoading(true);
    const req =
      target === "snapshots"
        ? api.listSnapshots(null).then((snaps) => {
            setSnapshots(snaps);
            if (snaps.length >= 2) {
              setNewerId((prev) => prev ?? snaps[0].id);
              setOlderId((prev) => prev ?? snaps[1].id);
            }
          })
        : target === "runs"
          ? api.cleanupHistory().then(setRuns)
          : target === "logs"
            ? api.listCleanupLogs(200).then(setLogs)
            : api
                .listDiagnosticLogs(200)
                .then(setDiagLines)
                .catch(() => setDiagLines([]));

    req
      .then(() => loadedTabsRef.current.add(target))
      .catch(() => {})
      .finally(() => setLoading(false));
  }, []);

  useEffect(() => {
    loadTab(tab, false);
  }, [tab, loadTab]);

  const runDiff = () => {
    if (!olderId || !newerId || olderId === newerId) return;
    api
      .diffSnapshots(olderId, newerId)
      .then(setDiff)
      .catch((err) => alert(tx(err)));
  };

  const freedByCategory = useMemo(() => {
    void i18n.language;
    const map = new Map<string, number>();
    let total = 0;
    for (const l of logs) {
      if (l.status === "failed" || l.status === "blocked") continue;
      total += l.bytes;
      map.set(l.category, (map.get(l.category) ?? 0) + l.bytes);
    }
    const palette = ["#3b82f6", "#10b981", "#8b5cf6", "#f59e0b", "#06b6d4", "#ec4899"];
    const items = Array.from(map.entries())
      .sort((a, b) => b[1] - a[1])
      .map(([cat, bytes], idx) => ({
        key: cat,
        label: logCategoryLabel(cat),
        value: bytes,
        valueLabel: formatBytes(bytes),
        color: palette[idx % palette.length],
      }));
    return { total, items };
  }, [logs, i18n.language]);

  const rowPad = density === "compact" ? "py-1.5" : "py-2.5";
  const rowsIn = useEntrance(snapshots.length > 0, tab);

  return (
    <div className="sc-stagger flex flex-col gap-4 min-h-[calc(100vh-110px)]">
      <div className="flex items-start justify-between flex-wrap gap-3">
        <div>
          <h1 className="m-0 text-[18px] font-semibold tracking-[-0.02em] text-fg-primary">
            {t("history.title")}
          </h1>
          <p className="m-0 mt-1 text-[13px] text-fg-secondary">{t("history.subtitle")}</p>
        </div>

        <div className="flex items-center gap-2 flex-wrap">
          <SegmentedControl
            ariaLabel={t("history.section")}
            value={tab}
            onChange={setTab}
            options={[
              {
                value: "snapshots",
                label: t("history.snapshots"),
                count: snapshots.length || undefined,
              },
              { value: "runs", label: t("history.cleanups"), count: runs.length || undefined },
              { value: "logs", label: t("history.logsTab"), count: logs.length || undefined },
              {
                value: "diagnostics",
                label: t("history.diagnostics"),
                count: diagLines.length || undefined,
              },
            ]}
          />
          {(tab === "snapshots" || tab === "logs") && (
            <DensityToggle density={density} onChange={setDensity} />
          )}
          <Button size="sm" onClick={() => loadTab(tab, true)} disabled={loading}>
            <RefreshCw size={13} className={loading ? "animate-spin" : ""} />
            {loading ? t("history.loading") : t("common.refresh")}
          </Button>
        </div>
      </div>

      <InlineActivityBanner
        active={loading}
        variant="floating"
        delayMs={240}
        title={t("history.refreshing")}
        detail={t("history.refreshingHint")}
      />

      {tab === "snapshots" ? (
        <div key="snapshots" className="sc-stagger flex flex-col gap-4 flex-1">
          <Collapse open={snapshots.length >= 1}>
            {snapshots.length >= 1 && <HistoryAnalyticsBento snapshots={snapshots} />}
          </Collapse>

          <Collapse open={snapshots.length >= 2}>
            {snapshots.length >= 2 && (
              <Card className="flex flex-col gap-3">
                <div className="flex items-center gap-2 font-semibold text-[13.5px] text-fg-primary">
                  <GitCompare size={15} className="text-accent" />
                  {t("history.compareTitle")}
                </div>

                <div className="flex items-center gap-2.5 flex-wrap">
                  <label className="text-[12px] text-fg-secondary flex items-center gap-1.5">
                    {t("history.previous")}
                    <select
                      className="h-8 px-2.5 rounded-[7px] bg-canvas border border-border-default text-[12px] text-fg-primary focus:border-accent focus:outline-none"
                      value={olderId ?? ""}
                      onChange={(e) => setOlderId(Number(e.target.value))}
                    >
                      {snapshots.map((s) => (
                        <option key={s.id} value={s.id}>
                          #{s.id} · {s.driveRoot} · {formatTimestamp(s.scannedAt)} (
                          {formatBytes(s.scannedAllocatedBytes)})
                        </option>
                      ))}
                    </select>
                  </label>

                  <label className="text-[12px] text-fg-secondary flex items-center gap-1.5">
                    {t("history.later")}
                    <select
                      className="h-8 px-2.5 rounded-[7px] bg-canvas border border-border-default text-[12px] text-fg-primary focus:border-accent focus:outline-none"
                      value={newerId ?? ""}
                      onChange={(e) => setNewerId(Number(e.target.value))}
                    >
                      {snapshots.map((s) => (
                        <option key={s.id} value={s.id}>
                          #{s.id} · {s.driveRoot} · {formatTimestamp(s.scannedAt)} (
                          {formatBytes(s.scannedAllocatedBytes)})
                        </option>
                      ))}
                    </select>
                  </label>

                  <Button
                    variant="primary"
                    size="sm"
                    onClick={runDiff}
                    disabled={!olderId || !newerId || olderId === newerId}
                  >
                    {t("history.compare")}
                  </Button>
                </div>

                <Collapse open={Boolean(diff)}>
                  {diff && (
                    <div className="flex flex-col gap-3 pt-2 border-t border-border-subtle">
                      <div className="flex items-center gap-4 flex-wrap text-[12.5px]">
                        <span className="text-fg-secondary">
                          {t("history.totalChange")}{" "}
                          <strong
                            className={`mono ${
                              diff.allocatedDeltaBytes > 0
                                ? "text-danger-text"
                                : "text-success-text"
                            }`}
                          >
                            {diff.allocatedDeltaBytes >= 0 ? "+" : "-"}
                            {formatBytes(Math.abs(diff.allocatedDeltaBytes))}
                          </strong>
                        </span>
                        <span className="text-fg-secondary">
                          {t("history.filesChange")}{" "}
                          <strong className="mono text-fg-primary">
                            {diff.fileCountDelta >= 0 ? "+" : ""}
                            {formatNumber(diff.fileCountDelta)}
                          </strong>
                        </span>
                      </div>

                      {diff.topDirDeltas.length > 0 && (
                        <div className="flex flex-col gap-1">
                          <div className="text-[11.5px] font-medium text-fg-muted">
                            {t("history.topChanges")}
                          </div>
                          {diff.topDirDeltas.slice(0, 8).map((d) => (
                            <div
                              key={d.name}
                              className="flex items-center justify-between gap-3 px-2.5 py-1.5 rounded-[6px] bg-canvas border border-border-subtle text-[12px]"
                            >
                              <span className="mono text-fg-secondary truncate" title={d.name}>
                                {d.name}
                              </span>
                              <span
                                className={`mono font-medium shrink-0 ${
                                  d.deltaBytes > 0 ? "text-danger-text" : "text-success-text"
                                }`}
                              >
                                {d.deltaBytes >= 0 ? "+" : "-"}
                                {formatBytes(Math.abs(d.deltaBytes))}
                              </span>
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  )}
                </Collapse>
              </Card>
            )}
          </Collapse>

          {loading && snapshots.length === 0 ? null : snapshots.length === 0 ? (
            <EmptyState
              icon={<History size={18} />}
              title={t("history.empty")}
              description={t("history.emptyHint")}
            />
          ) : (
            <Card padded={false} className="overflow-hidden flex-1">
              <div
                className={`min-h-[360px] h-[calc(100vh-360px)] overflow-y-auto overflow-x-hidden ${rowsIn}`}
              >
                <div className="sticky top-0 z-10 grid grid-cols-[minmax(0,1fr)_90px] sm:grid-cols-[54px_76px_minmax(0,1fr)_104px_92px_72px] items-center gap-2 px-3.5 py-2.5 border-b border-border-default bg-shell backdrop-blur-md text-[11.5px] font-medium text-fg-muted">
                  <span className="hidden sm:inline">{t("history.id")}</span>
                  <span className="hidden sm:inline">{t("history.drive")}</span>
                  <span>{t("history.date")}</span>
                  <span className="text-right">{t("history.measured")}</span>
                  <span className="hidden sm:inline text-right">{t("history.files")}</span>
                  <span className="hidden sm:inline text-right">{t("history.duration")}</span>
                </div>
                {snapshots.map((s) => (
                  <div
                    key={s.id}
                    className={`grid grid-cols-[minmax(0,1fr)_90px] sm:grid-cols-[54px_76px_minmax(0,1fr)_104px_92px_72px] items-center gap-2 px-3.5 ${rowPad} border-b border-border-subtle text-[12.5px] hover:bg-elevated/55 transition-colors`}
                  >
                    <span className="hidden sm:inline mono text-fg-muted">#{s.id}</span>
                    <div className="hidden sm:block">
                      <Badge tone="accent">{s.driveRoot}</Badge>
                    </div>
                    <div className="min-w-0">
                      <div className="text-fg-primary tabular truncate">
                        {formatTimestamp(s.scannedAt)}
                      </div>
                      <div className="sm:hidden text-[11px] text-fg-muted mono mt-0.5">
                        {t("history.snapshotOption", {
                          id: s.id,
                          drive: s.driveRoot,
                          files: s.fileCount,
                        })}
                      </div>
                    </div>
                    <span className="mono text-right font-medium text-fg-primary">
                      {formatBytes(s.scannedAllocatedBytes)}
                    </span>
                    <span className="hidden sm:inline mono text-right text-fg-secondary">
                      {formatNumber(s.fileCount)}
                    </span>
                    <span className="hidden sm:inline mono text-right text-fg-muted">
                      {formatSeconds(s.durationMs)}
                    </span>
                  </div>
                ))}
              </div>
            </Card>
          )}
        </div>
      ) : tab === "runs" ? (
        <CleanupRunsPanel
          key="runs"
          runs={runs}
          loading={loading}
          openRunId={openRunId}
          onReview={onReview}
        />
      ) : tab === "logs" ? (
        <div key="logs" className="sc-stagger flex flex-col gap-4 flex-1">
          <Collapse open={freedByCategory.items.length > 0}>
            {freedByCategory.items.length > 0 && (
              <Card className="flex flex-col gap-2">
                <div className="flex items-center justify-between flex-wrap gap-2">
                  <span className="text-[13px] font-semibold text-fg-primary">
                    {t("history.freedByCategory")}
                  </span>
                  <span className="mono text-[12.5px] font-semibold text-success">
                    {formatBytes(freedByCategory.total)}
                  </span>
                </div>
                <HorizontalBarChart items={freedByCategory.items} maxItems={6} />
              </Card>
            )}
          </Collapse>
          <CleanupLogsTable logs={logs} density={density} />
        </div>
      ) : (
        <Card key="diagnostics" className="sc-stagger flex flex-col gap-3 flex-1">
          <div className="flex items-center justify-between flex-wrap gap-2">
            <div>
              <h2 className="m-0 text-[14px] font-semibold text-fg-primary">
                {t("history.appLogs")}
              </h2>
              <p className="m-0 mt-0.5 text-[12px] text-fg-secondary">
                <Trans
                  i18nKey="history.diagHint"
                  values={{ path: "%APPDATA%\\ScanCleaner\\logs\\app-*.log" }}
                  components={{ code: <code className="mono" /> }}
                />
              </p>
            </div>
            <Button size="sm" onClick={() => api.openLogsFolder().catch(() => {})}>
              <FolderOpen size={13} />
              {t("history.openLogs")}
            </Button>
          </div>
          {diagLines.length === 0 ? (
            <div className="py-8 text-center text-[12.5px] text-fg-muted">
              {t("history.noLogs")}
            </div>
          ) : (
            <div className="min-h-[380px] h-[calc(100vh-300px)] overflow-y-auto rounded-[10px] bg-canvas border border-border-default p-3 mono text-[11.5px] text-fg-secondary flex flex-col gap-1">
              {diagLines.map((line, i) => (
                <div
                  key={`${i}-${line.slice(0, 24)}`}
                  className={
                    line.includes("[ERROR]")
                      ? "text-danger-text"
                      : line.includes("[WARN]")
                        ? "text-warning-text"
                        : ""
                  }
                >
                  {line}
                </div>
              ))}
            </div>
          )}
        </Card>
      )}
    </div>
  );
}
