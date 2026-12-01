import { useCallback, useMemo, useState } from "react";
import type { SearchRow } from "../lib/ipc";
import { rowKey } from "../lib/searchModel";

/** The rows ticked in the results, by identity, with what the actions need to know about them. */
export function useSearchSelection() {
  const [selected, setSelected] = useState<Map<string, SearchRow>>(() => new Map());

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

  const rows = useMemo(() => [...selected.values()], [selected]);
  const summary = useMemo(
    () => ({
      count: rows.length,
      bytes: rows.reduce((sum, r) => sum + r.allocatedBytes, 0),
      protectedCount: rows.filter((r) => r.isProtected).length,
    }),
    [rows],
  );

  return { selected, rows, summary, toggle, replace, clear };
}
