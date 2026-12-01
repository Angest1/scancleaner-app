import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { SearchRow } from "../lib/ipc";
import { rowKey } from "../lib/searchModel";

interface Options {
  /** The search on screen. It changes with every refresh of the same query too. */
  searchId: number | null;
  /** Goes up when the results are those of another query: the selection does not carry over. */
  generation: number;
  /**
   * The rows of the search on screen whose path is one of `paths`, or `null` if it was replaced
   * while they were being read (the next result checks the selection again).
   */
  revalidate: (paths: string[]) => Promise<SearchRow[] | null>;
}

/**
 * The rows ticked in the results, with what the actions need to know about them. A new query
 * clears them; a refresh of the same query keeps the ones that are still results, found again by
 * path because the numbers of a refreshed search are not the ones the rows had.
 */
export function useSearchSelection({ searchId, generation, revalidate }: Options) {
  const [selected, setSelected] = useState<Map<string, SearchRow>>(() => new Map());
  // The search the selected rows were last checked against.
  const [settledId, setSettledId] = useState(searchId);

  const toggle = useCallback((row: SearchRow) => {
    setSelected((prev) => {
      const next = new Map(prev);
      const key = rowKey(row);
      if (next.has(key)) next.delete(key);
      else next.set(key, row);
      return next;
    });
  }, []);

  const replace = useCallback((rows: SearchRow[]) => {
    setSelected(new Map(rows.filter((r) => !r.gone).map((r) => [rowKey(r), r])));
  }, []);

  const clear = useCallback(() => setSelected(new Map()), []);

  const current = useRef(selected);
  useEffect(() => {
    current.current = selected;
  }, [selected]);

  // Another query: nothing selected before is on the list.
  useEffect(() => {
    void generation;
    clear();
  }, [generation, clear]);

  // The same query, refreshed: what was ticked and is still a result stays ticked, with the row
  // as it is now (its size or protection may have changed); what vanished is dropped.
  const lastGeneration = useRef(generation);
  useEffect(() => {
    void searchId;
    if (lastGeneration.current !== generation || current.current.size === 0) {
      lastGeneration.current = generation;
      setSettledId(searchId);
      return;
    }
    let alive = true;
    // Only the selected rows are asked for, not the list: it can hold 50 000.
    revalidate([...current.current.values()].map((r) => r.fullPath))
      .then((rows) => {
        if (!alive || !rows) return;
        const byPath = new Map(rows.filter((r) => !r.gone).map((r) => [r.fullPath, r]));
        const next = new Map<string, SearchRow>();
        // What is ticked now, which may have changed while the rows were being read.
        for (const old of current.current.values()) {
          const now = byPath.get(old.fullPath);
          if (now) next.set(rowKey(now), now);
        }
        setSelected(next);
        setSettledId(searchId);
      })
      // The rows cannot be checked: better no selection than one that may name other items.
      .catch(() => {
        if (!alive) return;
        setSelected(new Map());
        setSettledId(searchId);
      });
    return () => {
      alive = false;
    };
  }, [searchId, generation, revalidate]);

  const rows = useMemo(() => [...selected.values()], [selected]);
  const summary = useMemo(
    () => ({
      count: rows.length,
      bytes: rows.reduce((sum, r) => sum + r.allocatedBytes, 0),
      protectedCount: rows.filter((r) => r.isProtected).length,
    }),
    [rows],
  );

  // Between the refreshed results and the check of what was selected, the numbers of the rows
  // may name other items: nothing is done with the selection in that moment.
  const settling = selected.size > 0 && settledId !== searchId;

  return { selected, rows, summary, settling, toggle, replace, clear };
}
