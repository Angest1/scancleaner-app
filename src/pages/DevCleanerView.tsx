import { CheckSquare, Code2, RefreshCw, Search, ShieldCheck, Square, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { DevCleanupModal } from "../components/DevCleanupModal";
import { DevCandidateRow } from "../components/dev-cleaner/DevCandidateRow";
import { DevProjectRootsCard } from "../components/dev-cleaner/DevProjectRootsCard";
import {
  DEV_CATEGORY_COLORS,
  DEV_CATEGORY_ORDER,
  DevSummaryCharts,
} from "../components/dev-cleaner/DevSummaryCharts";
import { DockerWslCard } from "../components/dev-cleaner/DockerWslCard";
import { InlineActivityBanner } from "../components/ui/ActionMotion";
import { Button } from "../components/ui/Button";
import { Card } from "../components/ui/Card";
import { type CategoryTreeNode, CategoryTreeSidebar } from "../components/ui/CategoryTreeSidebar";
import { Collapse } from "../components/ui/Collapse";
import { AlertBanner, EmptyState } from "../components/ui/Feedback";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { SelectionActionBar } from "../components/ui/SelectionActionBar";
import { useEntrance } from "../hooks/useEntrance";
import { formatBytes } from "../lib/format";
import {
  type DevCandidate,
  type DevCleanerConfig,
  type DevCleanupPlan,
  type DevCleanupResult,
  type DevRuleCategory,
  api,
} from "../lib/ipc";
import { categoryLabel } from "../lib/labels";
import { tx } from "../lib/messages";

interface DevCleanerViewProps {
  isElevated: boolean;
  syncRevision?: number;
  onRelaunchAdmin: () => void;
}

export function DevCleanerView({
  isElevated,
  syncRevision = 0,
  onRelaunchAdmin,
}: DevCleanerViewProps) {
  const { t, i18n } = useTranslation();
  const [config, setConfig] = useState<DevCleanerConfig>({
    projectRoots: [],
    minProjectAgeDays: 30,
    disabledRuleIds: [],
  });
  const [report, setReport] = useState<Awaited<ReturnType<typeof api.devScan>> | null>(null);
  const [loading, setLoading] = useState(false);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [activeCat, setActiveCat] = useState<string>("all");
  const [search, setSearch] = useState("");
  const [levelFilter, setLevelFilter] = useState<"all" | "seguro" | "revisar">("all");

  const [useRecycleBin, setUseRecycleBin] = useState(false);
  const [activePlan, setActivePlan] = useState<DevCleanupPlan | null>(null);
  const [executing, setExecuting] = useState(false);
  const [result, setResult] = useState<DevCleanupResult | null>(null);

  const runScan = useCallback((cfg: DevCleanerConfig, preserve = false, silent = false) => {
    if (!silent) setLoading(true);
    api
      .devScan(cfg)
      .then((res) => {
        setReport(res);
        setSelectedIds((prev) =>
          preserve
            ? new Set([...prev].filter((id) => res.candidates.some((c) => c.id === id)))
            : new Set(res.candidates.filter((c) => c.preselected).map((c) => c.id)),
        );
      })
      .catch((err) => alert(tx(err)))
      .finally(() => {
        if (!silent) setLoading(false);
      });
  }, []);

  const configRef = useRef(config);
  configRef.current = config;

  useEffect(() => {
    api.devGetConfig().then((cfg) => {
      setConfig(cfg);
      runScan(cfg, false, false);
    });
  }, [runScan]);

  useEffect(() => {
    if (syncRevision > 0) runScan(configRef.current, true, true);
  }, [syncRevision, runScan]);

  const persistConfig = (next: DevCleanerConfig, rescan = false) => {
    setConfig(next);
    api
      .devSaveConfig(next)
      .then(() => rescan && runScan(next))
      .catch((err) => alert(tx(err)));
  };

  const addRootIfNew = (root: string) => {
    if (config.projectRoots.some((r) => r.toLowerCase() === root.toLowerCase())) return;
    persistConfig({ ...config, projectRoots: [...config.projectRoots, root] }, true);
  };

  const handlePickFolder = () => {
    api
      .devPickProjectRoot()
      .then((picked) => picked && addRootIfNew(picked))
      .catch((err) => alert(tx(err)));
  };

  const handleRemoveRoot = (root: string) =>
    persistConfig({ ...config, projectRoots: config.projectRoots.filter((r) => r !== root) }, true);

  const isLocked = useCallback(
    (c: DevCandidate) => (c.requiresAdmin && !isElevated) || c.blockedReason !== null,
    [isElevated],
  );

  const toggleItem = (c: DevCandidate) => {
    if (isLocked(c)) return;
    setSelectedIds((prev) => {
      const next = new Set(prev);
      next.has(c.id) ? next.delete(c.id) : next.add(c.id);
      return next;
    });
  };

  const allCandidates = report?.candidates ?? [];
  const selectedCandidates = useMemo(
    () => allCandidates.filter((c) => selectedIds.has(c.id) && !isLocked(c)),
    [allCandidates, selectedIds, isLocked],
  );
  const selectedBytes = useMemo(
    () => selectedCandidates.reduce((acc, c) => acc + c.sizeBytes, 0),
    [selectedCandidates],
  );

  const treeNodes = useMemo<CategoryTreeNode[]>(() => {
    void i18n.language;
    const map = new Map<DevRuleCategory, DevCandidate[]>();
    for (const c of allCandidates) {
      if (levelFilter !== "all" && c.nivel !== levelFilter) continue;
      const list = map.get(c.categoria) ?? [];
      list.push(c);
      map.set(c.categoria, list);
    }
    return DEV_CATEGORY_ORDER.filter((cat) => map.has(cat)).map((cat) => {
      const items = map.get(cat) ?? [];
      return {
        id: cat,
        label: categoryLabel(cat),
        count: items.length,
        bytes: items.reduce((a, b) => a + b.sizeBytes, 0),
        color: DEV_CATEGORY_COLORS[cat],
      };
    });
  }, [allCandidates, levelFilter, i18n.language]);

  const visibleCandidates = useMemo(() => {
    const q = search.trim().toLowerCase();
    return allCandidates.filter((c) => {
      if (levelFilter !== "all" && c.nivel !== levelFilter) return false;
      if (activeCat !== "all" && c.categoria !== activeCat) return false;
      if (!q) return true;
      return (
        tx(c.nombre).toLowerCase().includes(q) ||
        c.path.toLowerCase().includes(q) ||
        c.ruleId.toLowerCase().includes(q)
      );
    });
  }, [allCandidates, levelFilter, activeCat, search]);

  const selectableVisible = useMemo(
    () => visibleCandidates.filter((c) => !isLocked(c)),
    [visibleCandidates, isLocked],
  );
  const allVisibleSelected =
    selectableVisible.length > 0 && selectableVisible.every((c) => selectedIds.has(c.id));

  const toggleSelectVisible = () =>
    setSelectedIds((prev) => {
      const next = new Set(prev);
      for (const c of selectableVisible) {
        if (allVisibleSelected) next.delete(c.id);
        else next.add(c.id);
      }
      return next;
    });

  const rowsIn = useEntrance(visibleCandidates.length > 0, `${activeCat}-${levelFilter}`);
  const openPreview = (recycleOption: boolean) => {
    if (selectedCandidates.length === 0) return;
    setUseRecycleBin(recycleOption);
    setResult(null);
    api
      .devPreview(
        selectedCandidates.map((candidate) => ({ candidate, useRecycleBin: recycleOption })),
      )
      .then(setActivePlan)
      .catch((err) => alert(tx(err)));
  };

  const handleExecute = () => {
    if (!activePlan) return;
    setExecuting(true);
    api
      .devExecute(activePlan.planId)
      .then(setResult)
      .catch((err) => alert(tx(err)))
      .finally(() => setExecuting(false));
  };

  return (
    <div className="sc-stagger flex flex-col gap-4 pb-6">
      <div className="flex items-start justify-between flex-wrap gap-3">
        <div>
          <h1 className="m-0 text-[18px] font-semibold tracking-[-0.02em] text-fg-primary">
            {t("dev.view.title")}
          </h1>
          <p className="m-0 mt-1 text-[13px] text-fg-secondary text-pretty">
            {t("dev.view.subtitle")}
          </p>
        </div>

        <div className="flex items-center gap-2 flex-wrap">
          <Button onClick={() => runScan(config)} disabled={loading}>
            <RefreshCw size={13} className={loading ? "animate-spin" : ""} />
            {loading ? t("dev.view.scanning") : t("dev.view.rescan")}
          </Button>
          <Button
            variant="primary"
            disabled={selectedCandidates.length === 0}
            onClick={() => openPreview(false)}
          >
            <ShieldCheck size={13} />
            {t("dev.view.dryRun", {
              count: selectedCandidates.length,
              size: formatBytes(selectedBytes),
            })}
          </Button>
        </div>
      </div>

      <InlineActivityBanner
        active={loading}
        variant={!report ? "centered" : "floating"}
        delayMs={!report ? 180 : 280}
        title={t("dev.view.loading")}
        detail={t("dev.view.loadingHint")}
      />

      <DevSummaryCharts report={report} onSelectCategory={setActiveCat} />

      <DevProjectRootsCard
        config={config}
        onPickFolder={handlePickFolder}
        onAddManualRoot={addRootIfNew}
        onRemoveRoot={handleRemoveRoot}
        onChangeAgeDays={(days) => persistConfig({ ...config, minProjectAgeDays: days }, false)}
      />

      <Collapse open={Boolean(report && report.runningDevProcesses.length > 0)}>
        {report && report.runningDevProcesses.length > 0 && (
          <AlertBanner tone="warning">
            <Trans
              i18nKey="dev.view.runningProcesses"
              values={{ processes: report.runningDevProcesses.map(tx).join(", ") }}
              components={{ b: <strong className="mono" /> }}
            />
          </AlertBanner>
        )}
      </Collapse>

      <DockerWslCard info={report?.dockerWslInfo} />

      <div className="flex flex-col lg:flex-row gap-4 items-start">
        <CategoryTreeSidebar
          title={t("dev.view.ecosystems")}
          rootLabel={t("dev.view.allEcosystems")}
          totalCount={allCandidates.length}
          totalBytes={report?.totalRecoverableBytes ?? 0}
          nodes={treeNodes}
          selectedId={activeCat}
          onSelect={setActiveCat}
        />

        <div className="flex-1 min-w-0 w-full flex flex-col gap-3">
          <Card className="flex items-center justify-between flex-wrap gap-2.5 py-2.5">
            <div className="relative flex-1 min-w-[180px]">
              <Search
                size={13}
                className="absolute left-2.5 top-1/2 -translate-y-1/2 text-fg-muted pointer-events-none"
              />
              <input
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder={t("dev.view.searchPlaceholder")}
                className="w-full h-8 pl-8 pr-7 rounded-[8px] bg-canvas border border-border-default text-[12.5px] text-fg-primary placeholder:text-fg-muted focus:border-accent focus:outline-none"
              />
              {search && (
                <button
                  type="button"
                  onClick={() => setSearch("")}
                  aria-label={t("common.clearSearch")}
                  className="absolute right-2 top-1/2 -translate-y-1/2 text-fg-muted hover:text-fg-primary bg-transparent border-0 p-0.5 cursor-pointer"
                >
                  <X size={12} />
                </button>
              )}
            </div>

            <div className="flex items-center gap-2 flex-wrap">
              <SegmentedControl
                ariaLabel={t("dev.view.filterByLevel")}
                value={levelFilter}
                onChange={setLevelFilter}
                options={[
                  { value: "all", label: t("dev.view.all") },
                  { value: "seguro", label: t("common.safe") },
                  { value: "revisar", label: t("common.review") },
                ]}
              />
              <Button
                size="sm"
                onClick={toggleSelectVisible}
                disabled={selectableVisible.length === 0}
              >
                {allVisibleSelected ? <Square size={12} /> : <CheckSquare size={12} />}
                {allVisibleSelected ? t("dev.view.deselect") : t("common.selectView")}
              </Button>
            </div>
          </Card>

          {loading && !report ? null : visibleCandidates.length === 0 ? (
            <EmptyState
              icon={<Code2 size={18} />}
              title={t("dev.view.empty")}
              description={t("dev.view.emptyHint")}
            />
          ) : (
            <Card
              key={`${activeCat}-${levelFilter}`}
              padded={false}
              className="sc-reveal overflow-hidden"
            >
              <div
                className={`min-h-[360px] max-h-[calc(100vh-280px)] overflow-y-auto p-2.5 flex flex-col gap-1.5 ${rowsIn}`}
              >
                {visibleCandidates.map((item) => {
                  const locked = isLocked(item);
                  return (
                    <DevCandidateRow
                      key={item.id}
                      item={item}
                      locked={locked}
                      checked={selectedIds.has(item.id) && !locked}
                      isElevated={isElevated}
                      onToggle={toggleItem}
                      onRelaunchAdmin={onRelaunchAdmin}
                    />
                  );
                })}
              </div>
            </Card>
          )}
        </div>
      </div>

      <SelectionActionBar
        count={selectedCandidates.length}
        bytes={selectedBytes}
        actionLabel={t("dev.view.openDryRun")}
        onClear={() => setSelectedIds(new Set())}
        onAction={() => openPreview(false)}
      />

      {activePlan && (
        <DevCleanupModal
          plan={activePlan}
          executing={executing}
          result={result}
          useRecycleBin={useRecycleBin}
          onToggleRecycleBin={(val) => openPreview(val)}
          onExecute={handleExecute}
          onClose={() => {
            const hadResult = result !== null;
            setActivePlan(null);
            setResult(null);
            if (hadResult) runScan(config);
          }}
        />
      )}
    </div>
  );
}
