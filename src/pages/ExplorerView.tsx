import { FolderTree, Home, RefreshCw, ShieldAlert } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { BreadcrumbBar } from "../components/BreadcrumbBar";
import { CategoryCharts } from "../components/CategoryCharts";
import { SystemFilesPanel } from "../components/SystemFilesPanel";
import { TopEntriesTable } from "../components/TopEntriesTable";
import { TreemapCanvas } from "../components/TreemapCanvas";
import { TreemapLegend } from "../components/TreemapLegend";
import { HorizontalBarChart } from "../components/charts/HorizontalBarChart";
import { DriveSwitcherCard } from "../components/explorer/DriveSwitcherCard";
import { CompressFolderModal } from "../components/tools/CompressFolderModal";
import { Button } from "../components/ui/Button";
import { Card } from "../components/ui/Card";
import { Collapse } from "../components/ui/Collapse";
import { ExportButtons } from "../components/ui/ExportButtons";
import { EmptyState } from "../components/ui/Feedback";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { useGrowthMap, useRequestedFolder } from "../hooks/useExplorerGrowth";
import { useThrottledValue } from "../hooks/useThrottledValue";
import { colorForCategory, formatBytes } from "../lib/format";
import i18n from "../lib/i18n";
import {
  type CategoryBreakdown,
  type DriveInfo,
  type ScanProgress,
  type ScanSummary,
  type TopEntryDto,
  type TreemapLayoutDto,
  type TreemapNodeDto,
  api,
} from "../lib/ipc";
import { tx } from "../lib/messages";

/** The live index may change several times per second; the view follows it at this pace. */
const SYNC_REFRESH_MS = 2000;

/** Keeps the previous value when a refresh brings nothing new, so nothing is redrawn. */
const keepIfSame =
  <T,>(next: T) =>
  (prev: T): T =>
    JSON.stringify(prev) === JSON.stringify(next) ? prev : next;

interface ExplorerViewProps {
  scanSummary: ScanSummary | null;
  summaries: ScanSummary[];
  drives: DriveInfo[];
  scanningDrive: string | null;
  progress: ScanProgress | null;
  rulesPath: string;
  isElevated: boolean;
  syncRevision: number;
  onSelectDrive: (rootPath: string) => void;
  onRescanDrive: (rootPath: string) => void;
  onGoHome: () => void;
  onRelaunchAdmin: () => void;
  onQueueCleanup: (path: string, category: string) => void;
  onToast: (message: string) => void;
}

export function ExplorerView({
  scanSummary,
  summaries,
  drives,
  scanningDrive,
  progress,
  rulesPath,
  isElevated,
  syncRevision: liveRevision,
  onSelectDrive,
  onRescanDrive,
  onGoHome,
  onRelaunchAdmin,
  onQueueCleanup,
  onToast,
}: ExplorerViewProps) {
  const { t } = useTranslation();
  const [nodeId, setNodeId] = useState(0);
  const [compressPath, setCompressPath] = useState<string | null>(null);
  const [treemapLayout, setTreemapLayout] = useState<TreemapLayoutDto | null>(null);
  const [loadingTreemap, setLoadingTreemap] = useState(true);
  const [viewport, setViewport] = useState({ width: 0, height: 0 });
  const [rankingKind, setRankingKind] = useState<"dirs" | "files">("dirs");
  const [topEntries, setTopEntries] = useState<TopEntryDto[]>([]);
  const [breakdown, setBreakdown] = useState<CategoryBreakdown | null>(null);
  const [colorBy, setColorBy] = useState<"type" | "origin" | "growth">("type");
  const [tab, setTab] = useState<"ranking" | "categories" | "system">("ranking");
  const [deniedPaths, setDeniedPaths] = useState<string[]>([]);
  const [showDenied, setShowDenied] = useState(false);
  const [protectionRevision, setProtectionRevision] = useState(0);

  const syncRevision = useThrottledValue(liveRevision, SYNC_REFRESH_MS);
  const activeRoot = scanSummary?.rootPath ?? null;
  const growth = useGrowthMap(activeRoot, colorBy === "growth", syncRevision);
  useRequestedFolder(activeRoot, setNodeId, onSelectDrive);
  const currentPathRef = useRef<string | undefined>(undefined);
  currentPathRef.current = treemapLayout?.fullPath;
  const shownKeyRef = useRef("");
  const onToastRef = useRef(onToast);
  onToastRef.current = onToast;

  const handleViewportChange = useCallback((width: number, height: number) => {
    setViewport((prev) =>
      Math.abs(prev.width - width) < 4 && Math.abs(prev.height - height) < 4
        ? prev
        : { width, height },
    );
  }, []);

  useEffect(() => {
    if (!activeRoot) return;
    setNodeId(0);
    setTreemapLayout(null);
    shownKeyRef.current = "";
    setLoadingTreemap(true);
  }, [activeRoot]);

  useEffect(() => {
    if (!activeRoot) return;
    void syncRevision;
    api
      .getCategoryBreakdown(activeRoot)
      .then((b) => setBreakdown(keepIfSame<CategoryBreakdown | null>(b)))
      .catch(() => {});
    api
      .getAccessDenied(200, activeRoot)
      .then((p) => setDeniedPaths(keepIfSame(p)))
      .catch(() => {});
  }, [activeRoot, syncRevision]);

  useEffect(() => {
    if (!activeRoot) return;
    void protectionRevision;
    void syncRevision;
    let current = true;

    // If current folder disappeared externally during auto-sync, navigate to nearest ancestor + toast
    const currentPath = currentPathRef.current;
    if (syncRevision > 0 && nodeId !== 0 && currentPath) {
      api
        .resolveValidNode(currentPath, activeRoot)
        .then(([resolvedId, stillExists, resolvedPath]) => {
          if (current && !stillExists) {
            setNodeId(resolvedId);
            onToastRef.current(i18n.t("explorer.folderGone", { path: resolvedPath }));
          }
        })
        .catch(() => {});
    }

    if (viewport.width > 0 && viewport.height > 0) {
      // Dim only while opening another folder: a background refresh swaps the map in place.
      const key = `${activeRoot}|${nodeId}`;
      if (shownKeyRef.current !== key) setLoadingTreemap(true);
      api
        .getTreemapLayout(nodeId, viewport.width, viewport.height, activeRoot, 3, 140)
        .then((layout) => {
          if (!current) return;
          shownKeyRef.current = key;
          setTreemapLayout(keepIfSame<TreemapLayoutDto | null>(layout));
        })
        .catch(() => {})
        .finally(() => current && setLoadingTreemap(false));
    }
    api
      .getTopEntries(nodeId, rankingKind, 100, activeRoot)
      .then((entries) => current && setTopEntries(keepIfSame(entries)))
      .catch(() => {});
    return () => {
      current = false;
    };
  }, [
    activeRoot,
    nodeId,
    rankingKind,
    protectionRevision,
    syncRevision,
    viewport.width,
    viewport.height,
  ]);

  const indexedSet = useMemo(
    () => new Set(summaries.map((s) => s.rootPath.toUpperCase())),
    [summaries],
  );
  const availableDrives = useMemo(() => drives.filter((d) => d.available), [drives]);

  if (!scanSummary) {
    return (
      <EmptyState
        fullHeight
        icon={<FolderTree size={20} />}
        title={t("explorer.empty")}
        description={t("explorer.emptyHint")}
        action={
          <Button variant="primary" onClick={onGoHome}>
            <Home size={13} />
            {t("nav.goHome")}
          </Button>
        }
      />
    );
  }

  const handleOpenExplorer = (path: string) => {
    api.openInExplorer(path).catch((err) => alert(tx(err)));
  };

  const handleReloadRules = () => {
    api
      .reloadRules()
      .then(setBreakdown)
      .catch((err) => alert(tx(err)));
  };

  const handleProtectPath = (fullPath: string, isDir: boolean) => {
    api
      .protectionAdd(
        fullPath,
        isDir ? "carpeta-recursiva" : "archivo",
        t("explorer.protectedFromExplorer"),
        false,
      )
      .then(() => setProtectionRevision((v) => v + 1))
      .catch((err) => alert(tx(err)));
  };

  const skippedLinks = scanSummary.stats.symlinksSkipped + scanSummary.stats.junctionsSkipped;

  return (
    <div className="sc-stagger flex flex-col gap-4">
      {/* Multi-drive switcher + Scan summary strip */}
      <DriveSwitcherCard
        scanSummary={scanSummary}
        availableDrives={availableDrives}
        indexedSet={indexedSet}
        scanningDrive={scanningDrive}
        progress={progress}
        skippedLinks={skippedLinks}
        onSelectDrive={onSelectDrive}
        onRescanDrive={onRescanDrive}
        onToggleDenied={() => setShowDenied((v) => !v)}
      />

      <Collapse open={showDenied && deniedPaths.length > 0}>
        <Card className="border-warning-border bg-warning-soft/50">
          <div className="flex items-center justify-between flex-wrap gap-2 mb-2">
            <div className="flex items-center gap-2 font-semibold text-[13px] text-fg-primary">
              <ShieldAlert size={15} className="text-warning" />
              {t("explorer.deniedPaths", { count: deniedPaths.length })}
            </div>
            {!isElevated && (
              <Button variant="warning" size="sm" onClick={onRelaunchAdmin}>
                {t("explorer.restartAsAdmin")}
              </Button>
            )}
          </div>
          <div className="max-h-[140px] overflow-auto mono text-[11.5px] text-fg-secondary flex flex-col gap-0.5">
            {deniedPaths.map((p) => (
              <div key={p} className="truncate">
                {p}
              </div>
            ))}
          </div>
        </Card>
      </Collapse>

      {/* Treemap container */}
      <Card className="flex flex-col gap-3">
        <div className="flex items-center justify-between flex-wrap gap-2.5">
          <BreadcrumbBar
            breadcrumbs={treemapLayout?.breadcrumbs ?? []}
            onSelectNode={(id) => setNodeId(id)}
          />
          <div className="flex items-center gap-3 flex-wrap">
            <ExportButtons
              source={activeRoot ? { kind: "view", driveRoot: activeRoot, nodeId } : null}
              onMessage={onToast}
            />
            <span className="text-[12px] text-fg-muted">{t("explorer.colorBy")}</span>
            <SegmentedControl
              ariaLabel={t("explorer.colorTreemapBy")}
              value={colorBy}
              onChange={setColorBy}
              options={[
                { value: "type", label: t("explorer.type") },
                { value: "origin", label: t("explorer.origin") },
                { value: "growth", label: t("explorer.growth") },
              ]}
            />
          </div>
        </div>

        <TreemapCanvas
          nativeRects={treemapLayout?.rects ?? []}
          loading={loadingTreemap}
          colorBy={colorBy}
          growth={growth}
          onViewportChange={handleViewportChange}
          onDrillDown={(id) => setNodeId(id)}
          onOpenExplorer={handleOpenExplorer}
          onSendToCleanup={(n: TreemapNodeDto) => onQueueCleanup(n.fullPath, n.originCat)}
          onProtectPath={(n: TreemapNodeDto) => handleProtectPath(n.fullPath, n.kind === "dir")}
          onCompressFolder={(n: TreemapNodeDto) => setCompressPath(n.fullPath)}
        />
        <TreemapLegend growth={colorBy === "growth" ? (growth ? "on" : "empty") : "off"} />
      </Card>

      {/* Bottom analysis tabs */}
      <Card className="flex flex-col gap-3.5">
        <div className="flex items-center justify-between flex-wrap gap-2.5">
          <SegmentedControl
            ariaLabel={t("explorer.analysisPanel")}
            value={tab}
            onChange={setTab}
            options={[
              { value: "ranking", label: t("explorer.ranking") },
              { value: "categories", label: t("explorer.categories") },
              { value: "system", label: t("systemFiles.title") },
            ]}
          />

          {tab === "ranking" ? (
            <SegmentedControl
              ariaLabel={t("explorer.rankingType")}
              value={rankingKind}
              onChange={setRankingKind}
              options={[
                { value: "dirs", label: t("explorer.folders") },
                { value: "files", label: t("explorer.files") },
              ]}
            />
          ) : (
            <div className="flex items-center gap-2">
              <span className="mono text-[11.5px] text-fg-muted" title={rulesPath}>
                rules.json
              </span>
              <Button size="sm" onClick={handleReloadRules}>
                <RefreshCw size={12} />
                {t("explorer.reloadRules")}
              </Button>
            </div>
          )}
        </div>

        <div key={tab} className="sc-stagger">
          {tab === "ranking" ? (
            <div className="sc-stagger flex flex-col gap-4">
              {topEntries.length > 0 && (
                <div className="p-3 rounded-[10px] bg-canvas/60 border border-border-subtle">
                  <div className="text-[11.5px] font-medium text-fg-muted mb-2">
                    {rankingKind === "dirs" ? t("explorer.topDirs") : t("explorer.topFiles")}
                  </div>
                  <HorizontalBarChart
                    maxItems={6}
                    onSelectItem={rankingKind === "dirs" ? (k) => setNodeId(Number(k)) : undefined}
                    items={topEntries.slice(0, 6).map((e) => ({
                      key: String(e.nodeId),
                      label: e.name,
                      sublabel:
                        rankingKind === "dirs"
                          ? t("explorer.filesShort", { count: e.fileCount })
                          : undefined,
                      value: e.allocatedBytes,
                      valueLabel: formatBytes(e.allocatedBytes),
                      color: colorForCategory(colorBy === "type" ? e.typeCat : e.originCat),
                    }))}
                  />
                </div>
              )}
              <TopEntriesTable
                entries={topEntries}
                kind={rankingKind}
                onDrillDown={(id) => setNodeId(id)}
                onOpenExplorer={handleOpenExplorer}
                onSendToCleanup={(entry) => onQueueCleanup(entry.fullPath, entry.originCat)}
                onProtectPath={(entry) => handleProtectPath(entry.fullPath, rankingKind === "dirs")}
              />
            </div>
          ) : tab === "categories" ? (
            <CategoryCharts breakdown={breakdown} />
          ) : (
            <SystemFilesPanel driveRoot={scanSummary.rootPath} />
          )}
        </div>
      </Card>
      {compressPath && (
        <CompressFolderModal path={compressPath} onClose={() => setCompressPath(null)} />
      )}
    </div>
  );
}
