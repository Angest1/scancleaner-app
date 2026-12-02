import { useCallback, useEffect, useRef, useState } from "react";
import { type SearchQuery, type SearchRow, type SearchSummary, api } from "../lib/ipc";
import { tx } from "../lib/messages";
import {
  SEARCH_DEBOUNCE_MS,
  SEARCH_REFRESH_MS,
  emptyQuery,
  isQueryEmpty,
} from "../lib/searchModel";

/** Rows fetched at once while the list scrolls. */
export const PAGE_SIZE = 200;
/** Rows fetched at once when everything is selected. */
const BULK_PAGE = 2_000;
/** A page that fails this many times in a row is an error to show, not a reason to ask again. */
const MAX_PAGE_FAILURES = 2;

interface UseSearchOptions {
  /** Nothing runs while the search is closed. */
  enabled: boolean;
  /** Changes when the index changes: the results are asked for again, at a calm pace. */
  syncRevision: number;
}

/**
 * Runs the search in the engine as the query changes: waits `SEARCH_DEBOUNCE_MS` after the last
 * change, ignores whatever answers from an older query (the engine also stops it) and hands
 * the rows by page.
 *
 * Two kinds of run. A new query replaces everything (`generation` goes up). A refresh (the index
 * changed, or the list asked for it) runs the same query again and swaps the results in only when
 * the rows around the scroll position are ready, so the list neither empties nor jumps.
 */
export function useSearch({ enabled, syncRevision }: UseSearchOptions) {
  const [query, setQuery] = useState<SearchQuery>(emptyQuery);
  const [summary, setSummary] = useState<SearchSummary | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [running, setRunning] = useState(false);
  // Moves each time a page arrives, so the list draws again.
  const [version, setVersion] = useState(0);
  const [nonce, setNonce] = useState(0);
  // Goes up when the results are those of another query, not of the same one refreshed.
  const [generation, setGeneration] = useState(0);

  const pages = useRef(new Map<number, SearchRow[]>());
  const pending = useRef(new Set<number>());
  const latest = useRef(0);
  const shownId = useRef<number | null>(null);
  const shownQuery = useRef<SearchQuery | null>(null);
  const inFlight = useRef(false);
  const failures = useRef(0);
  const visible = useRef({ first: 0, last: 0 });

  const clearRows = useCallback(() => {
    pages.current.clear();
    pending.current.clear();
    shownId.current = null;
    shownQuery.current = null;
  }, []);

  // The engine stops what it is doing for a search nobody will look at.
  const stopEngine = useCallback(() => {
    if (!inFlight.current) return;
    inFlight.current = false;
    api.searchRun(emptyQuery()).catch(() => {});
  }, []);

  useEffect(() => {
    // Both only ask for the results again.
    void nonce;
    if (!enabled) {
      stopEngine();
      return;
    }
    const mine = ++latest.current;
    if (isQueryEmpty(query)) {
      stopEngine();
      clearRows();
      setSummary(null);
      setError(null);
      setRunning(false);
      setGeneration((g) => g + 1);
      setVersion((v) => v + 1);
      return;
    }
    const refresh = shownQuery.current === query && shownId.current !== null;
    const timer = window.setTimeout(
      () => {
        if (!refresh) setRunning(true);
        inFlight.current = true;
        api
          .searchRun(query)
          .then(async (s) => {
            if (mine !== latest.current || s.cancelled) return;
            // The rows around the scroll position come with the answer; the rest, when asked.
            const { first, last } = visible.current;
            const wanted = refresh
              ? new Set([
                  Math.max(0, Math.floor(first / PAGE_SIZE) - 1),
                  ...Array.from(
                    { length: Math.floor(last / PAGE_SIZE) - Math.floor(first / PAGE_SIZE) + 2 },
                    (_, i) => Math.floor(first / PAGE_SIZE) + i,
                  ),
                ])
              : new Set([0]);
            const loaded = new Map<number, SearchRow[]>();
            await Promise.all(
              [...wanted]
                .filter((p) => p * PAGE_SIZE < s.shown)
                .map(async (p) =>
                  loaded.set(p, await api.searchPage(s.searchId, p * PAGE_SIZE, PAGE_SIZE)),
                ),
            );
            if (mine !== latest.current) return;
            pages.current = loaded;
            pending.current.clear();
            shownId.current = s.searchId;
            shownQuery.current = query;
            failures.current = 0;
            setError(null);
            setSummary(s);
            if (!refresh) setGeneration((g) => g + 1);
            setVersion((v) => v + 1);
          })
          .catch((err) => {
            if (mine !== latest.current) return;
            clearRows();
            setSummary(null);
            setError(tx(err));
            setGeneration((g) => g + 1);
            setVersion((v) => v + 1);
          })
          .finally(() => {
            if (mine === latest.current) {
              inFlight.current = false;
              setRunning(false);
            }
          });
      },
      refresh ? 0 : SEARCH_DEBOUNCE_MS,
    );
    return () => window.clearTimeout(timer);
  }, [query, enabled, nonce, clearRows, stopEngine]);

  // The index changes often while something writes to the disk: one refresh at a time, never
  // closer than `SEARCH_REFRESH_MS` to the one before.
  const seenRevision = useRef(syncRevision);
  const lastRefresh = useRef(0);
  const refreshTimer = useRef<number | undefined>(undefined);
  useEffect(() => {
    if (seenRevision.current === syncRevision) return;
    seenRevision.current = syncRevision;
    // Closed: the search asks again when it opens.
    if (!enabled || refreshTimer.current !== undefined) return;
    const wait = Math.max(0, lastRefresh.current + SEARCH_REFRESH_MS - Date.now());
    refreshTimer.current = window.setTimeout(() => {
      refreshTimer.current = undefined;
      lastRefresh.current = Date.now();
      setNonce((n) => n + 1);
    }, wait);
  }, [syncRevision, enabled]);
  useEffect(() => () => window.clearTimeout(refreshTimer.current), []);

  const loadPage = useCallback((page: number) => {
    const id = shownId.current;
    if (id === null || pages.current.has(page) || pending.current.has(page)) return;
    pending.current.add(page);
    api
      .searchPage(id, page * PAGE_SIZE, PAGE_SIZE)
      .then((rows) => {
        if (shownId.current !== id) return;
        failures.current = 0;
        pages.current.set(page, rows);
        setVersion((v) => v + 1);
      })
      .catch((err) => {
        // Replaced by a refresh that is under way or done: its rows come in their own time.
        if (shownId.current !== id || inFlight.current) return;
        failures.current += 1;
        // The results were replaced on the engine's side: ask again, but not for ever.
        if (failures.current <= MAX_PAGE_FAILURES) setNonce((n) => n + 1);
        else setError(tx(err));
      })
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
      visible.current = { first, last };
      for (let p = Math.floor(first / PAGE_SIZE); p <= Math.floor(last / PAGE_SIZE); p++) {
        loadPage(p);
      }
    },
    [loadPage],
  );

  /**
   * Every row of the search, for selecting them all. `null` if the results were replaced while
   * they were being read: those rows belong to a search that is not on screen any more.
   */
  const fetchAll = useCallback(async (): Promise<SearchRow[] | null> => {
    const id = shownId.current;
    const total = summary?.shown ?? 0;
    if (id === null) return [];
    const all: SearchRow[] = [];
    try {
      for (let offset = 0; offset < total; offset += BULK_PAGE) {
        all.push(...(await api.searchPage(id, offset, BULK_PAGE)));
      }
    } catch (err) {
      if (shownId.current !== id) return null;
      throw err;
    }
    return shownId.current === id ? all : null;
  }, [summary]);

  /**
   * Of the rows of the search on screen, those whose path is in `paths`, as they are now. `null`
   * if the results were replaced while asking, which includes the engine having already swapped
   * the search for a newer one the window has not shown yet: the next result checks again.
   */
  const revalidate = useCallback(async (paths: string[]): Promise<SearchRow[] | null> => {
    const id = shownId.current;
    if (id === null) return [];
    let rows: SearchRow[];
    try {
      rows = await api.searchRevalidate(id, paths);
    } catch (err) {
      if (shownId.current !== id || String(err).includes("errors.search.expired")) return null;
      throw err;
    }
    return shownId.current === id ? rows : null;
  }, []);

  const rerun = useCallback(() => setNonce((n) => n + 1), []);

  return {
    query,
    setQuery,
    summary,
    error,
    running,
    version,
    generation,
    searchId: summary?.searchId ?? null,
    rowAt,
    ensureRange,
    fetchAll,
    revalidate,
    rerun,
  };
}
