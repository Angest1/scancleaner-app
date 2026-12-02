import { useVirtualizer } from "@tanstack/react-virtual";
import { File, Folder, FolderOpen, Lock, MoreHorizontal, ShieldPlus, Trash2 } from "lucide-react";
import { useCallback, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useDeferredReorder } from "../hooks/useDeferredReorder";
import { useEntrance } from "../hooks/useEntrance";
import { previewRow } from "../hooks/useQuickLook";
import { colorForCategory, formatBytes, formatUnixTs } from "../lib/format";
import type { TopEntryDto } from "../lib/ipc";
import { tx } from "../lib/messages";
import { ORIGIN_META, ORIGIN_ORDER } from "./explorer/origins";
import { Badge } from "./ui/Badge";
import { Button } from "./ui/Button";
import { DetailDrawer, DetailField } from "./ui/DetailDrawer";
import { PathDisplay } from "./ui/PathDisplay";
import {
  DensityToggle,
  type SortDir,
  SortHeaderButton,
  type TableDensity,
} from "./ui/TableToolbar";

interface TopEntriesTableProps {
  entries: TopEntryDto[];
  kind: "dirs" | "files";
  onDrillDown: (nodeId: number) => void;
  onOpenExplorer: (path: string) => void;
  onSendToCleanup: (entry: TopEntryDto) => void;
  onProtectPath: (entry: TopEntryDto) => void;
}

type SortKey = "name" | "size" | "date";

export function TopEntriesTable({
  entries,
  kind,
  onDrillDown,
  onOpenExplorer,
  onSendToCleanup,
  onProtectPath,
}: TopEntriesTableProps) {
  const { t } = useTranslation();
  const originLabel = (key: string) => (ORIGIN_META[key] ? t(ORIGIN_META[key].label) : key);
  const parentRef = useRef<HTMLDivElement>(null);
  const [sortKey, setSortKey] = useState<SortKey>("size");
  const [sortDir, setSortDir] = useState<SortDir>("desc");
  const [originFilter, setOriginFilter] = useState<string>("all");
  const [density, setDensity] = useState<TableDensity>("comfortable");
  const [inspected, setInspected] = useState<TopEntryDto | null>(null);

  const handleSort = (key: SortKey) => {
    setSortDir((d) =>
      sortKey === key ? (d === "asc" ? "desc" : "asc") : key === "name" ? "asc" : "desc",
    );
    setSortKey(key);
  };

  const categoryCounts = useMemo(() => {
    const counts = new Map<string, number>();
    for (const e of entries) {
      counts.set(e.originCat, (counts.get(e.originCat) ?? 0) + 1);
    }
    return ORIGIN_ORDER.filter((k) => counts.has(k)).map((k) => ({
      key: k,
      count: counts.get(k) ?? 0,
      cleanable: ORIGIN_META[k]?.cleanable ?? false,
    }));
  }, [entries]);

  const sorted = useMemo(() => {
    const list =
      originFilter === "all" ? [...entries] : entries.filter((e) => e.originCat === originFilter);
    const mult = sortDir === "asc" ? 1 : -1;
    list.sort((a, b) => {
      if (sortKey === "name") return a.name.localeCompare(b.name) * mult;
      if (sortKey === "date") return (a.lastWriteTs - b.lastWriteTs) * mult;
      return (a.allocatedBytes - b.allocatedBytes) * mult;
    });
    return list;
  }, [entries, originFilter, sortKey, sortDir]);

  const getRowKey = useCallback((item: TopEntryDto) => item.nodeId, []);
  const { items: stableRows, containerProps } = useDeferredReorder(sorted, getRowKey, 1000);
  const rowsIn = useEntrance(stableRows.length > 0, `${kind}-${originFilter}`);
  const rowHeight = density === "compact" ? 42 : 54;

  const virtualizer = useVirtualizer({
    count: stableRows.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => rowHeight,
    overscan: 8,
  });

  if (entries.length === 0) {
    return (
      <div className="py-8 text-center text-[12.5px] text-fg-muted border border-border-subtle rounded-[10px] bg-canvas/60">
        {t("explorer.table.empty")}
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-2.5">
      <div className="flex items-center justify-between flex-wrap gap-2 text-[11.5px] text-fg-muted">
        <div className="flex items-center gap-1.5 flex-wrap">
          <button
            type="button"
            onClick={() => setOriginFilter("all")}
            className={`inline-flex items-center gap-1.5 h-6.5 px-2.5 rounded-full text-[11.5px] font-medium border cursor-pointer transition-colors ${
              originFilter === "all"
                ? "bg-accent-soft text-accent border-accent-border"
                : "bg-canvas text-fg-secondary border-border-default hover:text-fg-primary"
            }`}
          >
            {t("explorer.table.all")} <span className="mono opacity-80">{entries.length}</span>
          </button>
          {categoryCounts.map((c) => (
            <button
              key={c.key}
              type="button"
              onClick={() => setOriginFilter(c.key)}
              className={`inline-flex items-center gap-1.5 h-6.5 px-2.5 rounded-full text-[11.5px] font-medium border cursor-pointer transition-colors ${
                originFilter === c.key
                  ? "bg-accent-soft text-accent border-accent-border"
                  : "bg-canvas text-fg-secondary border-border-default hover:text-fg-primary"
              }`}
            >
              <span
                className="w-2 h-2 rounded-full shrink-0"
                style={{ backgroundColor: colorForCategory(c.key) }}
              />
              {originLabel(c.key)}
              <span className="mono opacity-75">{c.count}</span>
            </button>
          ))}
        </div>
        <DensityToggle density={density} onChange={setDensity} />
      </div>

      <div className="border border-border-default rounded-[10px] overflow-hidden bg-canvas/40">
        <div
          ref={parentRef}
          {...containerProps}
          className="min-h-[340px] h-[calc(100vh-440px)] max-h-[680px] overflow-y-auto overflow-x-hidden"
        >
          <div className="sticky top-0 z-10 grid grid-cols-[minmax(0,1fr)_88px_40px] md:grid-cols-[minmax(0,1fr)_128px_104px_92px_118px] items-center gap-2 px-3 py-2 border-b border-border-default bg-shell backdrop-blur-md">
            <SortHeaderButton
              label={t("explorer.table.path")}
              active={sortKey === "name"}
              dir={sortDir}
              onClick={() => handleSort("name")}
            />
            <span className="hidden md:inline text-[11.5px] font-medium text-fg-muted">
              {t("explorer.table.category")}
            </span>
            <SortHeaderButton
              label={t("explorer.table.onDisk")}
              active={sortKey === "size"}
              dir={sortDir}
              align="right"
              onClick={() => handleSort("size")}
            />
            <div className="hidden md:flex justify-end">
              <SortHeaderButton
                label={t("explorer.table.modified")}
                active={sortKey === "date"}
                dir={sortDir}
                align="right"
                onClick={() => handleSort("date")}
              />
            </div>
            <span className="text-right text-[11.5px] font-medium text-fg-muted">
              <span className="hidden md:inline">{t("explorer.table.actions")}</span>
            </span>
          </div>

          <div
            className={rowsIn}
            style={{ height: `${virtualizer.getTotalSize()}px`, position: "relative" }}
          >
            {virtualizer.getVirtualItems().map((vRow) => {
              const item = stableRows[vRow.index];
              if (!item) return null;
              const meta = ORIGIN_META[item.originCat];
              return (
                <div
                  key={item.nodeId}
                  {...(kind === "files" ? previewRow(item.fullPath) : {})}
                  className="group grid grid-cols-[minmax(0,1fr)_88px_40px] md:grid-cols-[minmax(0,1fr)_128px_104px_92px_118px] items-center gap-2 px-3 border-b border-border-subtle hover:bg-elevated/65 transition-colors duration-140"
                  style={{
                    position: "absolute",
                    top: 0,
                    left: 0,
                    width: "100%",
                    height: `${rowHeight}px`,
                    transform: `translateY(${vRow.start}px)`,
                  }}
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    {kind === "dirs" ? (
                      <Folder size={15} className="text-accent shrink-0" />
                    ) : (
                      <File size={15} className="text-fg-muted shrink-0" />
                    )}
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-1.5 min-w-0">
                        <button
                          type="button"
                          onClick={() =>
                            kind === "dirs" ? onDrillDown(item.nodeId) : setInspected(item)
                          }
                          title={item.fullPath}
                          className="font-medium text-[12.5px] text-fg-primary hover:text-accent transition-colors truncate bg-transparent border-0 p-0 cursor-pointer text-left"
                        >
                          {item.name}
                        </button>
                        {item.isProtected && (
                          <Badge
                            tone="warning"
                            title={tx(item.protectionReason) || t("explorer.table.protectedPath")}
                          >
                            <Lock size={10} />
                            <span className="hidden lg:inline">
                              {t("explorer.table.protected")}
                            </span>
                          </Badge>
                        )}
                      </div>
                      {density === "comfortable" && (
                        <div className="flex items-center gap-2 text-[11px] text-fg-muted min-w-0">
                          <PathDisplay path={item.fullPath} maxChars={44} />
                          <span className="md:hidden shrink-0">{originLabel(item.originCat)}</span>
                        </div>
                      )}
                    </div>
                  </div>

                  <div className="hidden md:flex items-center">
                    <Badge tone={meta?.cleanable ? "success" : "neutral"}>
                      <span
                        className="w-1.5 h-1.5 rounded-full shrink-0"
                        style={{ backgroundColor: colorForCategory(item.originCat) }}
                      />
                      <span className="truncate">{originLabel(item.originCat)}</span>
                    </Badge>
                  </div>

                  <div className="mono text-right text-[12.5px] font-medium text-fg-primary">
                    {formatBytes(item.allocatedBytes)}
                  </div>

                  <div className="hidden md:block text-right text-[12px] text-fg-secondary tabular">
                    {formatUnixTs(item.lastWriteTs)}
                  </div>

                  <div className="flex justify-end items-center gap-1">
                    <div className="hidden md:flex items-center gap-1 opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 transition-opacity duration-140">
                      <Button
                        variant="ghost"
                        size="icon"
                        onClick={() => onOpenExplorer(item.fullPath)}
                        title={t("explorer.table.openInExplorer")}
                        aria-label={t("explorer.table.openItem", { name: item.name })}
                      >
                        <FolderOpen size={13} />
                      </Button>
                      {!item.isProtected && (
                        <Button
                          variant="ghost"
                          size="icon"
                          onClick={() => onProtectPath(item)}
                          title={t("explorer.table.protectPath")}
                          aria-label={t("explorer.table.protectItem", { name: item.name })}
                        >
                          <ShieldPlus size={13} className="text-accent" />
                        </Button>
                      )}
                      <Button
                        variant="danger"
                        size="icon"
                        disabled={item.isProtected}
                        onClick={() => !item.isProtected && onSendToCleanup(item)}
                        title={
                          item.isProtected
                            ? tx(item.protectionReason) || t("explorer.table.blacklistedPath")
                            : t("explorer.table.sendToCleanup")
                        }
                        aria-label={
                          item.isProtected
                            ? t("explorer.table.itemProtected", { name: item.name })
                            : t("explorer.table.sendItem", { name: item.name })
                        }
                      >
                        {item.isProtected ? <Lock size={13} /> : <Trash2 size={13} />}
                      </Button>
                    </div>
                    <Button
                      variant="ghost"
                      size="icon"
                      onClick={() => setInspected(item)}
                      title={t("explorer.table.inspect")}
                      aria-label={t("explorer.table.inspectItem", { name: item.name })}
                    >
                      <MoreHorizontal size={14} />
                    </Button>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>

      {inspected && (
        <DetailDrawer
          title={inspected.name}
          subtitle={
            kind === "dirs" ? t("explorer.table.folderOnDisk") : t("explorer.table.fileOnDisk")
          }
          badge={
            inspected.isProtected ? (
              <Badge tone="warning">
                <Lock size={10} />
                {t("explorer.table.protected")}
              </Badge>
            ) : undefined
          }
          onClose={() => setInspected(null)}
          footer={
            <>
              <Button onClick={() => onOpenExplorer(inspected.fullPath)}>
                <FolderOpen size={13} />
                {t("explorer.table.explorer")}
              </Button>
              {!inspected.isProtected && (
                <Button
                  onClick={() => {
                    onProtectPath(inspected);
                    setInspected(null);
                  }}
                >
                  <ShieldPlus size={13} className="text-accent" />
                  {t("explorer.table.protect")}
                </Button>
              )}
              <Button
                variant="danger"
                disabled={inspected.isProtected}
                onClick={() => {
                  if (!inspected.isProtected) {
                    onSendToCleanup(inspected);
                    setInspected(null);
                  }
                }}
              >
                <Trash2 size={13} />
                {t("explorer.table.clean")}
              </Button>
            </>
          }
        >
          <DetailField label={t("explorer.table.allocatedSize")}>
            <span className="mono text-[18px] font-semibold text-accent">
              {formatBytes(inspected.allocatedBytes)}
            </span>
          </DetailField>
          <DetailField label={t("explorer.table.fullPath")}>
            <div className="p-2.5 rounded-[8px] bg-canvas border border-border-default mono text-[12px] break-all">
              {inspected.fullPath}
            </div>
          </DetailField>
          <DetailField label={t("explorer.table.lastModified")}>
            <span className="tabular">{formatUnixTs(inspected.lastWriteTs)}</span>
          </DetailField>
          <DetailField label={t("explorer.table.cleanupCategory")}>
            <Badge tone={ORIGIN_META[inspected.originCat]?.cleanable ? "success" : "neutral"}>
              {originLabel(inspected.originCat)}
            </Badge>
          </DetailField>
          {inspected.isProtected && (
            <DetailField label={t("explorer.table.protectionReason")}>
              <span className="text-warning-text">
                {tx(inspected.protectionReason) || t("explorer.table.blacklisted")}
              </span>
            </DetailField>
          )}
        </DetailDrawer>
      )}
    </div>
  );
}
