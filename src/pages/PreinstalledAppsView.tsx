import { useVirtualizer } from "@tanstack/react-virtual";
import { ExternalLink, Lock, PackageMinus, RefreshCw, Search, Trash2 } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { RemovePreinstalledModal } from "../components/apps/RemovePreinstalledModal";
import { InlineActivityBanner } from "../components/ui/ActionMotion";
import { Badge } from "../components/ui/Badge";
import { Button } from "../components/ui/Button";
import { Card } from "../components/ui/Card";
import { AlertBanner, EmptyState } from "../components/ui/Feedback";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { SkeletonRows } from "../components/ui/SkeletonBlocks";
import { useEntrance } from "../hooks/useEntrance";
import { formatBytes } from "../lib/format";
import { api } from "../lib/ipc";
import type { PreinstalledApp, PreinstalledRemoval } from "../lib/ipcScheduledTypes";
import { tx } from "../lib/messages";

type Filter = "removable" | "all";

const ROW_HEIGHT = 58;

export function PreinstalledAppsView({ syncRevision = 0 }: { syncRevision?: number }) {
  const { t } = useTranslation();
  const [apps, setApps] = useState<PreinstalledApp[]>([]);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [filter, setFilter] = useState<Filter>("removable");
  const [search, setSearch] = useState("");
  const [loading, setLoading] = useState(true);
  const [confirming, setConfirming] = useState(false);
  const [results, setResults] = useState<PreinstalledRemoval[]>([]);
  const [error, setError] = useState<string | null>(null);
  const parentRef = useRef<HTMLDivElement>(null);

  const load = useCallback((silent = false) => {
    if (!silent) setLoading(true);
    return api
      .preinstalledList()
      .then((list) => {
        setApps(list);
        const free = new Set(list.filter((a) => !a.lockedReason).map((a) => a.fullName));
        setSelected((prev) => new Set([...prev].filter((n) => free.has(n))));
      })
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }, []);

  useEffect(() => {
    void load();
  }, [load]);
  useEffect(() => {
    if (syncRevision > 0) void load(true);
  }, [syncRevision, load]);

  const visible = useMemo(() => {
    const q = search.trim().toLowerCase();
    return apps.filter(
      (a) =>
        (filter === "all" || !a.lockedReason) &&
        (!q || a.name.toLowerCase().includes(q) || a.publisher.toLowerCase().includes(q)),
    );
  }, [apps, filter, search]);
  const rowsIn = useEntrance(visible.length > 0, filter);
  const chosen = apps.filter((a) => selected.has(a.fullName) && !a.lockedReason);

  const virtualizer = useVirtualizer({
    count: visible.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 8,
    initialRect: { width: 800, height: 600 },
  });

  const toggle = (app: PreinstalledApp) => {
    if (app.lockedReason) return;
    setSelected((prev) => {
      const next = new Set(prev);
      if (!next.delete(app.fullName)) next.add(app.fullName);
      return next;
    });
  };

  const openStore = (familyName: string) =>
    api.openStore(familyName).catch((e) => setError(String(e)));

  return (
    <div className="sc-stagger flex flex-col gap-4">
      <div className="flex items-start justify-between flex-wrap gap-3">
        <div>
          <h1 className="m-0 text-[18px] font-semibold tracking-[-0.02em] text-fg-primary">
            {t("preinstalled.title")}
          </h1>
          <p className="m-0 mt-1 text-[13px] text-fg-secondary text-pretty max-w-[72ch]">
            {t("preinstalled.subtitle")}
          </p>
        </div>
        <Button onClick={() => void load()} disabled={loading}>
          <RefreshCw size={13} className={loading ? "animate-spin" : ""} aria-hidden="true" />
          {t("common.refresh")}
        </Button>
      </div>

      <AlertBanner tone="info">{t("preinstalled.reinstallNotice")}</AlertBanner>
      {error && <AlertBanner tone="danger">{tx(error)}</AlertBanner>}
      {results.length > 0 && <RemovalResults results={results} onOpenStore={openStore} />}

      <div className="flex items-center justify-between flex-wrap gap-2">
        <div className="flex items-center flex-wrap gap-2">
          <SegmentedControl
            ariaLabel={t("preinstalled.filter")}
            value={filter}
            onChange={setFilter}
            options={[
              {
                value: "removable",
                label: t("preinstalled.removable"),
                count: apps.filter((a) => !a.lockedReason).length,
              },
              { value: "all", label: t("preinstalled.all"), count: apps.length },
            ]}
          />
          <label className="relative">
            <span className="sr-only">{t("preinstalled.search")}</span>
            <Search
              size={13}
              aria-hidden="true"
              className="absolute left-2.5 top-1/2 -translate-y-1/2 text-fg-secondary"
            />
            <input
              type="search"
              placeholder={t("preinstalled.searchPlaceholder")}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="h-8 pl-8 pr-2.5 w-[220px] rounded-[8px] bg-canvas border border-border-default text-[12.5px] text-fg-primary"
            />
          </label>
        </div>
        <Button variant="danger" disabled={chosen.length === 0} onClick={() => setConfirming(true)}>
          <Trash2 size={13} aria-hidden="true" />
          {t("preinstalled.uninstallSelected", { count: chosen.length })}
        </Button>
      </div>

      <InlineActivityBanner
        active={loading && apps.length === 0}
        variant="floating"
        delayMs={240}
        title={t("preinstalled.loading")}
        detail={t("preinstalled.loadingHint")}
      />

      {visible.length === 0 ? (
        loading ? (
          <SkeletonRows count={8} />
        ) : (
          <EmptyState
            icon={<PackageMinus size={18} />}
            title={t("preinstalled.empty")}
            description={t("preinstalled.emptyHint")}
          />
        )
      ) : (
        <Card padded={false} className="overflow-hidden">
          <div ref={parentRef} className="h-[calc(100vh-360px)] min-h-[320px] overflow-y-auto">
            <div className={`${rowsIn} relative`} style={{ height: virtualizer.getTotalSize() }}>
              {virtualizer.getVirtualItems().map((item) => {
                const app = visible[item.index];
                return (
                  <div
                    key={app.fullName}
                    className="absolute inset-x-0 top-0"
                    style={{ height: ROW_HEIGHT, transform: `translateY(${item.start}px)` }}
                  >
                    <AppRow
                      app={app}
                      checked={selected.has(app.fullName)}
                      onToggle={() => toggle(app)}
                      onOpenStore={() => openStore(app.familyName)}
                    />
                  </div>
                );
              })}
            </div>
          </div>
        </Card>
      )}

      {confirming && (
        <RemovePreinstalledModal
          apps={chosen}
          onClose={() => setConfirming(false)}
          onFailed={setError}
          onRemoved={(out) => {
            setConfirming(false);
            setResults(out);
            setSelected(new Set());
            void load(true);
          }}
        />
      )}
    </div>
  );
}

function AppRow({
  app,
  checked,
  onToggle,
  onOpenStore,
}: {
  app: PreinstalledApp;
  checked: boolean;
  onToggle: () => void;
  onOpenStore: () => void;
}) {
  const { t } = useTranslation();
  const locked = Boolean(app.lockedReason);
  return (
    <div className="h-full px-3.5 border-b border-border-subtle flex items-center gap-3 text-[12.5px]">
      <label
        className={`flex items-center gap-3 min-w-0 flex-1 ${locked ? "cursor-not-allowed" : "cursor-pointer"}`}
      >
        {locked ? (
          <Lock size={14} aria-hidden="true" className="w-4 shrink-0 text-fg-secondary" />
        ) : null}
        <input
          type="checkbox"
          aria-label={t("preinstalled.select", { name: app.name })}
          className={locked ? "sr-only" : "accent-accent w-4 h-4 shrink-0"}
          checked={checked && !locked}
          disabled={locked}
          onChange={onToggle}
        />
        <span className="min-w-0">
          <span className={`block truncate ${locked ? "text-fg-secondary" : "text-fg-primary"}`}>
            {app.name}
          </span>
          <span className="block truncate text-[11.5px] text-fg-secondary">
            {tx(app.lockedReason) ||
              `${app.publisher || t("apps.unknownPublisher")} · ${app.version}`}
          </span>
        </span>
      </label>
      {app.isSystem && <Badge>{t("nav.system")}</Badge>}
      <span className="mono text-right w-[84px] shrink-0 text-fg-primary">
        {app.sizeBytes === null ? "—" : formatBytes(app.sizeBytes)}
      </span>
      {locked ? (
        <span className="w-8 shrink-0" />
      ) : (
        <Button
          variant="ghost"
          size="icon"
          aria-label={t("preinstalled.viewInStoreOf", { name: app.name })}
          title={t("preinstalled.viewInStore")}
          onClick={onOpenStore}
        >
          <ExternalLink size={13} aria-hidden="true" />
        </Button>
      )}
    </div>
  );
}

function RemovalResults({
  results,
  onOpenStore,
}: {
  results: PreinstalledRemoval[];
  onOpenStore: (familyName: string) => void;
}) {
  const { t } = useTranslation();
  const ok = results.filter((r) => !r.error);
  const failed = results.filter((r) => r.error);
  return (
    <>
      {ok.length > 0 && (
        <AlertBanner tone="success">
          {t("preinstalled.removed")}
          <span className="flex flex-wrap gap-1.5 mt-1.5">
            {ok.map((r) => (
              <Button key={r.fullName} size="sm" onClick={() => onOpenStore(r.familyName)}>
                <ExternalLink size={12} aria-hidden="true" />
                {t("preinstalled.reinstall", { name: r.name })}
              </Button>
            ))}
          </span>
        </AlertBanner>
      )}
      {failed.length > 0 && (
        <AlertBanner tone="danger">
          {t("preinstalled.notRemoved")}
          <ul className="m-0 mt-1 pl-4 list-disc">
            {failed.map((r) => (
              <li key={r.fullName}>
                {r.name}: {tx(r.error)}
              </li>
            ))}
          </ul>
        </AlertBanner>
      )}
    </>
  );
}
