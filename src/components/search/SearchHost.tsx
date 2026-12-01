import { Download } from "lucide-react";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useSearch } from "../../hooks/useSearch";
import { useSearchSelection } from "../../hooks/useSearchSelection";
import { formatBytes, formatDurationMs } from "../../lib/format";
import {
  type CleanupTargetInput,
  type SavedSearch,
  type SearchQuery,
  type SearchRow,
  type SearchSortKey,
  api,
} from "../../lib/ipc";
import { tx } from "../../lib/messages";
import {
  activeFilterCount,
  dropNested,
  isFolderRow,
  isQueryEmpty,
  normalizeQuery,
} from "../../lib/searchModel";
import { Button } from "../ui/Button";
import { Collapse } from "../ui/Collapse";
import { AlertBanner } from "../ui/Feedback";
import { Modal } from "../ui/Modal";
import { SavedSearches } from "./SavedSearches";
import { SearchActionBar } from "./SearchActionBar";
import { SearchBar } from "./SearchBar";
import { SearchFilters } from "./SearchFilters";
import { SearchResults } from "./SearchResults";

/** Protection entries one action may add. */
export const MAX_PROTECT_AT_ONCE = 200;

interface SearchHostProps {
  open: boolean;
  /** Goes up each time `Ctrl+F` is pressed with the search already open. */
  focusSignal: number;
  /** A cleanup preview is on top: the search steps aside and keeps its state. */
  coveredByCleanup: boolean;
  /** Changes when the index changes. */
  syncRevision: number;
  /** Drives that have an index. */
  drives: string[];
  savedSearches: SavedSearch[];
  onSavedChange: (list: SavedSearch[]) => void;
  onClose: () => void;
  /** Hands the paths to the usual cleanup preview. */
  onDelete: (targets: CleanupTargetInput[]) => void;
  onToast: (message: string) => void;
}

/**
 * The global search: a bar, the filters, the list of results and what can be done with them.
 * It stays mounted while closed, so the last query is still there the next time.
 */
export function SearchHost({
  open,
  focusSignal,
  coveredByCleanup,
  syncRevision,
  drives,
  savedSearches,
  onSavedChange,
  onClose,
  onDelete,
  onToast,
}: SearchHostProps) {
  const { t } = useTranslation();
  const search = useSearch({ enabled: open, syncRevision });
  const selection = useSearchSelection({
    searchId: search.searchId,
    generation: search.generation,
    revalidate: search.revalidate,
  });
  const [filtersOpen, setFiltersOpen] = useState(false);
  // Goes up when a saved query is loaded, so the boxes of the filters read it again.
  const [loadedKey, setLoadedKey] = useState(0);
  const [busy, setBusy] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const filtersId = useId();
  const { query, setQuery, summary, searchId } = search;

  const visible = open && !coveredByCleanup;
  useEffect(() => {
    void focusSignal;
    if (!visible) return;
    const raf = window.requestAnimationFrame(() => {
      inputRef.current?.focus();
      inputRef.current?.select();
    });
    return () => window.cancelAnimationFrame(raf);
  }, [visible, focusSignal]);

  const patch = useCallback(
    (changes: Partial<SearchQuery>) => setQuery((q) => ({ ...q, ...changes })),
    [setQuery],
  );

  const sortBy = (key: SearchSortKey) =>
    setQuery((q) => ({
      ...q,
      sort: {
        key,
        descending: q.sort.key === key ? !q.sort.descending : key !== "name" && key !== "path",
      },
    }));

  const fail = (err: unknown) => onToast(tx(err));

  const applySaved = (saved: SavedSearch) => {
    setQuery(normalizeQuery(saved.query));
    setLoadedKey((k) => k + 1);
    setFiltersOpen(activeFilterCount(normalizeQuery(saved.query)) > 0);
  };

  const toggleAll = async () => {
    const total = summary?.shown ?? 0;
    if (selection.selected.size >= total) return selection.clear();
    setBusy(true);
    try {
      // `null`: another search took the place of this one while its rows were being read.
      const rows = await search.fetchAll();
      if (rows) selection.replace(rows);
    } catch (err) {
      fail(err);
    } finally {
      setBusy(false);
    }
  };

  const deleteSelection = () => {
    const rows = selection.rows.filter((r) => !r.isProtected && !r.gone);
    const keep = new Set(dropNested(rows.map((r) => r.fullPath)));
    const targets = rows
      .filter((r) => keep.has(r.fullPath))
      .map((r) => ({ path: r.fullPath, category: r.originCat, isTempDirContents: false }));
    if (targets.length > 0) onDelete(targets);
  };

  const protectSelection = async () => {
    const rows = selection.rows.filter((r) => !r.isProtected && !r.gone);
    // A protected folder protects what is inside it: only the outermost items need an entry.
    const outer = new Set(dropNested(rows.map((r) => r.fullPath)));
    const todo = rows.filter((r) => outer.has(r.fullPath));
    // Each entry is a write of the protection file: a limit, not thousands of calls in a row.
    if (todo.length > MAX_PROTECT_AT_ONCE) {
      return onToast(t("search.toast.protectLimit", { max: MAX_PROTECT_AT_ONCE }));
    }
    setBusy(true);
    let done = 0;
    try {
      for (const r of todo) {
        await api.protectionAdd(
          r.fullPath,
          isFolderRow(r) ? "carpeta-recursiva" : "archivo",
          t("search.protectedFromSearch"),
          false,
        );
        done += 1;
      }
    } catch (err) {
      fail(err);
    } finally {
      setBusy(false);
    }
    if (done > 0) {
      onToast(t("search.toast.protected", { count: done }));
      selection.clear();
      search.rerun();
    }
  };

  const exportRows = (rows: SearchRow[] | null) => {
    if (searchId === null) return;
    setBusy(true);
    api
      .searchExport(
        searchId,
        rows ? rows.map((r) => ({ driveRoot: r.driveRoot, nodeId: r.nodeId })) : null,
      )
      .then((path) => path && onToast(t("search.toast.exported", { path })))
      .catch(fail)
      .finally(() => setBusy(false));
  };

  if (!visible) return null;

  const filterCount = activeFilterCount(query);
  const idle = isQueryEmpty(query);
  const shown = summary?.shown ?? 0;

  return (
    <Modal
      title={t("search.title")}
      subtitle={t("search.subtitle")}
      maxWidthClass="max-w-[1120px]"
      onClose={onClose}
    >
      <SearchBar
        query={query}
        filterCount={filterCount}
        filtersOpen={filtersOpen}
        filtersId={filtersId}
        inputRef={inputRef}
        onNameChange={(name) => patch({ name })}
        onToggleFilters={() => setFiltersOpen((v) => !v)}
      />

      <Collapse open={filtersOpen}>
        <div id={filtersId} className="flex flex-col gap-2">
          <SearchFilters key={loadedKey} query={query} drives={drives} onChange={patch} />
          {filterCount > 0 && (
            <div>
              <Button
                size="sm"
                variant="ghost"
                onClick={() => {
                  setQuery((q) => ({ ...normalizeQuery(null), name: q.name, sort: q.sort }));
                  setLoadedKey((k) => k + 1);
                }}
              >
                {t("search.clearFilters")}
              </Button>
            </div>
          )}
        </div>
      </Collapse>

      <SavedSearches
        saved={savedSearches}
        canSave={!idle}
        onApply={applySaved}
        onSave={(name) =>
          api
            .searchSavedSave(name, query)
            .then(onSavedChange)
            .catch((err) => {
              fail(err);
              throw err;
            })
        }
        onDelete={(s) => api.searchSavedDelete(s.id).then(onSavedChange).catch(fail)}
      />

      <div className="flex items-center justify-between gap-3 flex-wrap min-h-7" aria-live="polite">
        <div className="text-[12.5px] text-fg-secondary">
          {search.running && !summary ? (
            t("search.searching")
          ) : summary && summary.totalMatches > 0 ? (
            <>
              <strong className="text-fg-primary mono">
                {t("search.summary", {
                  count: summary.totalMatches,
                  size: formatBytes(summary.totalBytes),
                })}
              </strong>
              <span className="ml-2 text-fg-muted">
                {t("search.took", { time: formatDurationMs(summary.elapsedMs) })}
              </span>
            </>
          ) : null}
        </div>
        {shown > 0 && (
          <Button size="sm" disabled={busy} onClick={() => exportRows(null)}>
            <Download size={13} />
            {t("search.action.exportAll")}
          </Button>
        )}
      </div>

      {summary?.truncated && (
        <AlertBanner tone="info">
          {t("search.truncated", { shown: summary.shown, total: summary.totalMatches })}
        </AlertBanner>
      )}

      <SearchResults
        summary={summary}
        error={search.error}
        idle={idle}
        version={search.version}
        sort={query.sort}
        selected={selection.selected}
        rowAt={search.rowAt}
        ensureRange={search.ensureRange}
        onSort={sortBy}
        onToggle={selection.toggle}
        onToggleAll={toggleAll}
        onOpenLocation={(row) => api.openInExplorer(row.fullPath).catch(fail)}
      />

      {selection.summary.count > 0 && (
        <SearchActionBar
          count={selection.summary.count}
          bytes={selection.summary.bytes}
          protectedCount={selection.summary.protectedCount}
          busy={busy || selection.settling}
          onOpenLocation={() => {
            const row = selection.rows[0];
            if (row) api.openInExplorer(row.fullPath).catch(fail);
          }}
          onProtect={protectSelection}
          onDelete={deleteSelection}
          onExport={() => exportRows(selection.rows)}
          onClear={selection.clear}
        />
      )}
    </Modal>
  );
}
