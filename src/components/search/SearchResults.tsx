import { useVirtualizer } from "@tanstack/react-virtual";
import { File, Folder, FolderOpen, Lock, SearchX, TextSearch } from "lucide-react";
import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { previewRow } from "../../hooks/useQuickLook";
import { formatBytes, formatUnixTs } from "../../lib/format";
import type { SearchQuery, SearchRow, SearchSortKey, SearchSummary } from "../../lib/ipc";
import { tx } from "../../lib/messages";
import { isFolderRow, rowKey } from "../../lib/searchModel";
import { Badge } from "../ui/Badge";
import { Button } from "../ui/Button";
import { AlertBanner, EmptyState } from "../ui/Feedback";
import { PathDisplay } from "../ui/PathDisplay";
import { SortHeaderButton } from "../ui/TableToolbar";

const ROW_HEIGHT = 46;
const COLUMNS =
  "grid-cols-[28px_minmax(0,1fr)_88px_36px] md:grid-cols-[28px_minmax(0,1.1fr)_minmax(0,1.4fr)_92px_100px_36px]";

interface SearchResultsProps {
  summary: SearchSummary | null;
  error: string | null;
  /** The query has nothing to search for yet. */
  idle: boolean;
  /** Redraws the list when a page arrives. */
  version: number;
  sort: SearchQuery["sort"];
  selected: Map<string, SearchRow>;
  rowAt: (index: number) => SearchRow | null;
  ensureRange: (first: number, last: number) => void;
  onSort: (key: SearchSortKey) => void;
  onToggle: (row: SearchRow) => void;
  onToggleAll: () => void;
  onOpenLocation: (row: SearchRow) => void;
}

export function SearchResults({
  summary,
  error,
  idle,
  version,
  sort,
  selected,
  rowAt,
  ensureRange,
  onSort,
  onToggle,
  onToggleAll,
  onOpenLocation,
}: SearchResultsProps) {
  const { t } = useTranslation();
  const parentRef = useRef<HTMLDivElement>(null);
  const count = summary?.shown ?? 0;
  const virtualizer = useVirtualizer({
    count,
    getScrollElement: () => parentRef.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 10,
  });
  const items = virtualizer.getVirtualItems();
  const first = items[0]?.index ?? 0;
  const last = items[items.length - 1]?.index ?? 0;
  const searchId = summary?.searchId;
  // Pages come in as the list scrolls, and again for each new search.
  useEffect(() => {
    if (count > 0 && searchId !== undefined) ensureRange(first, last);
  }, [first, last, count, searchId, ensureRange]);

  if (error) {
    return (
      <AlertBanner tone="danger" className="sc-appear">
        {error}
      </AlertBanner>
    );
  }
  if (idle || !summary) {
    return (
      <EmptyState
        icon={<TextSearch size={20} />}
        title={t("search.empty.startTitle")}
        description={t("search.empty.startHint")}
      />
    );
  }
  if (summary.totalMatches === 0) {
    return (
      <EmptyState
        icon={<SearchX size={20} />}
        title={t("search.empty.noneTitle")}
        description={t("search.empty.noneHint")}
      />
    );
  }

  const allSelected = count > 0 && selected.size >= count;
  const dir = sort.descending ? "desc" : "asc";
  void version;

  return (
    <div className="border border-border-default rounded-[10px] overflow-hidden bg-canvas/40">
      <div
        className={`grid ${COLUMNS} items-center gap-2 px-3 py-2 border-b border-border-default bg-shell`}
      >
        <input
          type="checkbox"
          aria-label={t("search.selectAll")}
          checked={allSelected}
          onChange={onToggleAll}
          className="accent-accent w-4 h-4"
        />
        <SortHeaderButton
          label={t("search.col.name")}
          active={sort.key === "name"}
          dir={dir}
          onClick={() => onSort("name")}
        />
        <div className="hidden md:block">
          <SortHeaderButton
            label={t("search.col.path")}
            active={sort.key === "path"}
            dir={dir}
            onClick={() => onSort("path")}
          />
        </div>
        <SortHeaderButton
          label={t("search.col.size")}
          active={sort.key === "size"}
          dir={dir}
          align="right"
          onClick={() => onSort("size")}
        />
        <div className="hidden md:flex justify-end">
          <SortHeaderButton
            label={t("search.col.modified")}
            active={sort.key === "modified"}
            dir={dir}
            align="right"
            onClick={() => onSort("modified")}
          />
        </div>
        <span />
      </div>

      <div
        ref={parentRef}
        className="h-[min(46vh,460px)] min-h-[220px] overflow-y-auto overflow-x-hidden"
      >
        <ul
          aria-label={t("search.results")}
          className="m-0 p-0 list-none"
          style={{ height: `${virtualizer.getTotalSize()}px`, position: "relative" }}
        >
          {items.map((v) => {
            const row = rowAt(v.index);
            return (
              <li
                key={row ? rowKey(row) : `pending-${v.index}`}
                {...(row && !row.gone && !isFolderRow(row) ? previewRow(row.fullPath, true) : {})}
                className={`group grid ${COLUMNS} items-center gap-2 px-3 border-b border-border-subtle hover:bg-elevated/65 transition-colors duration-140`}
                style={{
                  position: "absolute",
                  top: 0,
                  left: 0,
                  width: "100%",
                  height: `${ROW_HEIGHT}px`,
                  transform: `translateY(${v.start}px)`,
                }}
              >
                {row && !row.gone ? (
                  <ResultRow
                    row={row}
                    checked={selected.has(rowKey(row))}
                    onToggle={onToggle}
                    onOpenLocation={onOpenLocation}
                  />
                ) : (
                  <span aria-hidden="true" className="col-span-full h-3 rounded bg-elevated/70" />
                )}
              </li>
            );
          })}
        </ul>
      </div>
    </div>
  );
}

function ResultRow({
  row,
  checked,
  onToggle,
  onOpenLocation,
}: {
  row: SearchRow;
  checked: boolean;
  onToggle: (row: SearchRow) => void;
  onOpenLocation: (row: SearchRow) => void;
}) {
  const { t } = useTranslation();
  const folder = isFolderRow(row);
  return (
    <>
      <input
        type="checkbox"
        aria-label={t("search.selectRow", { name: row.name })}
        checked={checked}
        onChange={() => onToggle(row)}
        className="accent-accent w-4 h-4"
      />
      <div className="flex items-center gap-2 min-w-0">
        {folder ? (
          <Folder size={15} className="text-accent shrink-0" aria-hidden="true" />
        ) : (
          <File size={15} className="text-fg-muted shrink-0" aria-hidden="true" />
        )}
        <div className="min-w-0">
          <div className="flex items-center gap-1.5 min-w-0">
            <span className="font-medium text-[12.5px] text-fg-primary truncate" title={row.name}>
              {row.name}
            </span>
            {row.isProtected && (
              <Badge
                tone="warning"
                title={tx(row.protectionReason) || t("explorer.table.protectedPath")}
              >
                <Lock size={10} aria-hidden="true" />
                <span className="hidden lg:inline">{t("explorer.table.protected")}</span>
              </Badge>
            )}
            {row.isCloudOnly && <Badge tone="accent">{t("search.badge.cloud")}</Badge>}
            {row.isCompressed && <Badge>{t("search.badge.compressed")}</Badge>}
            {row.isHidden && <Badge>{t("search.badge.hidden")}</Badge>}
            {row.isSystem && <Badge>{t("search.badge.system")}</Badge>}
          </div>
          <div className="md:hidden text-[11px] text-fg-muted truncate mono" title={row.fullPath}>
            {row.fullPath}
          </div>
        </div>
      </div>
      <div className="hidden md:flex min-w-0 text-[11.5px] text-fg-muted">
        <PathDisplay path={row.fullPath} maxChars={58} />
      </div>
      <div className="mono text-right text-[12.5px] font-medium text-fg-primary">
        {formatBytes(row.allocatedBytes)}
      </div>
      <div className="hidden md:block text-right text-[12px] text-fg-secondary tabular">
        {formatUnixTs(row.lastWriteTs)}
      </div>
      <Button
        variant="ghost"
        size="icon"
        onClick={() => onOpenLocation(row)}
        title={t("search.action.openLocation")}
        aria-label={t("search.openLocationOf", { name: row.name })}
      >
        <FolderOpen size={13} />
      </Button>
    </>
  );
}
