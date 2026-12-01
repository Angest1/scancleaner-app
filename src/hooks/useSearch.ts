import { useCallback, useEffect, useRef, useState } from "react";
import { type SearchQuery, type SearchRow, type SearchSummary, api } from "../lib/ipc";
import { tx } from "../lib/messages";
import { SEARCH_DEBOUNCE_MS, emptyQuery, isQueryEmpty } from "../lib/searchModel";

/** Rows fetched at once while the list scrolls. */
export const PAGE_SIZE = 200;
/** Rows fetched at once when everything is selected. */
const BULK_PAGE = 2_000;

interface UseSearchOptions {
  /** Nothing runs while the search is closed. */
  enabled: boolean;
  /** Changes when the index changes: the results are asked for again. */
  syncRevision: number;
}

/**
 * Runs the search in the engine as the query changes: waits `SEARCH_DEBOUNCE_MS` after the last
 * change, ignores whatever answers from an older query (the engine also stops it) and hands
 * the rows by page.
 */
export function useSearch({ enabled, syncRevision }: UseSearchOptions) {
  const [query, setQuery] = useState<SearchQuery>(emptyQuery);
  const [summary, setSummary] = useState<SearchSummary | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [running, setRunning] = useState(false);
  // Moves each time a page arrives, so the list draws again.
  const [version, setVersion] = useState(0);
  const [nonce, setNonce] = useState(0);

  const pages = useRef(new Map<number, SearchRow[]>());
  const pending = useRef(new Set<number>());
  const latest = useRef(0);
  const shownId = useRef<number | null>(null);

  const clearRows = useCallback(() => {
    pages.current.clear();
    pending.current.clear();
    shownId.current = null;
  }, []);

  useEffect(() => {
    // Both only ask for the results again.
    void syncRevision;
    void nonce;
    if (!enabled) return;
    const mine = ++latest.current;
    if (isQueryEmpty(query)) {
      clearRows();
      setSummary(null);
      setError(null);
      setRunning(false);
      setVersion((v) => v + 1);
      return;
    }
    const timer = window.setTimeout(() => {
      setRunning(true);
      api
        .searchRun(query)
        .then(async (s) => {
          if (mine !== latest.current || s.cancelled) return;
          clearRows();
          shownId.current = s.searchId;
          setError(null);
          setSummary(s);
          if (s.shown > 0) {
            const first = await api.searchPage(s.searchId, 0, PAGE_SIZE);
            if (mine !== latest.current) return;
            pages.current.set(0, first);
          }
          setVersion((v) => v + 1);
        })
        .catch((err) => {
          if (mine !== latest.current) return;
          clearRows();
          setSummary(null);
          setError(tx(err));
          setVersion((v) => v + 1);
        })
        .finally(() => {
          if (mine === latest.current) setRunning(false);
        });
    }, SEARCH_DEBOUNCE_MS);
    return () => window.clearTimeout(timer);
  }, [query, enabled, syncRevision, nonce, clearRows]);

  const loadPage = useCallback((page: number) => {
    const id = shownId.current;
    if (id === null || pages.current.has(page) || pending.current.has(page)) return;
    pending.current.add(page);
    api
      .searchPage(id, page * PAGE_SIZE, PAGE_SIZE)
      .then((rows) => {
        if (shownId.current !== id) return;
        pages.current.set(page, rows);
        setVersion((v) => v + 1);
      })
      // The results were replaced on the engine's side: ask again.
      .catch(() => setNonce((n) => n + 1))
      .finally(() => pending.current.delete(page));
  }, []);

  /** The row at that position, or `null` while its page is on its way. */
  const rowAt = useCallback(
    (index: number): SearchRow | null =>
      pages.current.get(Math.floor(index / PAGE_SIZE))?.[index % PAGE_SIZE] ?? null,
    [],
  );

  /** Asks for the pages that hold rows `first` to `last`. */
  const ensureRange = useCallback(
    (first: number, last: number) => {
      for (let p = Math.floor(first / PAGE_SIZE); p <= Math.floor(last / PAGE_SIZE); p++) {
        loadPage(p);
      }
    },
    [loadPage],
  );

  /** Every row of the search, for selecting them all. */
  const fetchAll = useCallback(async (): Promise<SearchRow[]> => {
    const id = shownId.current;
    const total = summary?.shown ?? 0;
    if (id === null) return [];
    const all: SearchRow[] = [];
    for (let offset = 0; offset < total; offset += BULK_PAGE) {
      all.push(...(await api.searchPage(id, offset, BULK_PAGE)));
    }
    return all;
  }, [summary]);

  const rerun = useCallback(() => setNonce((n) => n + 1), []);

  return {
    query,
    setQuery,
    summary,
    error,
    running,
    version,
    searchId: summary?.searchId ?? null,
    rowAt,
    ensureRange,
    fetchAll,
    rerun,
  };
}
