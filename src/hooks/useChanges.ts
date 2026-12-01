import { useEffect, useState } from "react";
import {
  type HistoryChanges,
  type HistoryPoint,
  type HistorySince,
  dayOfDateInput,
  historyApi,
} from "../lib/ipcHistory";

export type SinceChoice = "yesterday" | "days7" | "days30" | "date";

export function sinceOf(choice: SinceChoice, date: string): HistorySince | null {
  if (choice === "yesterday") return { kind: "yesterday" };
  if (choice === "days7") return { kind: "days", value: 7 };
  if (choice === "days30") return { kind: "days", value: 30 };
  const day = dayOfDateInput(date);
  return day === null ? null : { kind: "day", value: day };
}

/** The history of a drive and what changed since the chosen day. */
export function useChanges(drive: string | null, choice: SinceChoice, date: string) {
  const [points, setPoints] = useState<HistoryPoint[]>([]);
  const [changes, setChanges] = useState<HistoryChanges | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    if (!drive) return;
    let current = true;
    const since = sinceOf(choice, date);
    setFailed(false);
    Promise.all([
      historyApi.overview(drive),
      since ? historyApi.changes(drive, since) : Promise.resolve(null),
    ])
      .then(([overview, found]) => {
        if (!current) return;
        setPoints(overview);
        setChanges(found);
      })
      .catch(() => current && setFailed(true));
    return () => {
      current = false;
    };
  }, [drive, choice, date]);

  return { points, changes, failed };
}
