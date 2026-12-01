import { useCallback, useState } from "react";
import type { CleanupMode, CleanupPlan, CleanupResult } from "../lib/ipc";
import { type DownloadsResult, downloadsApi } from "../lib/ipcDownloads";
import { REMOVED } from "./useEmpties";

/** The scan, the plan and the execution of the old downloads. Nothing is chosen by default. */
export function useDownloads() {
  const [result, setResult] = useState<DownloadsResult | null>(null);
  const [scanning, setScanning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [chosen, setChosen] = useState<Set<string>>(new Set());
  const [plan, setPlan] = useState<CleanupPlan | null>(null);
  const [outcome, setOutcome] = useState<CleanupResult | null>(null);
  const [executing, setExecuting] = useState(false);

  const scan = useCallback((minAgeDays: number | null) => {
    setScanning(true);
    setError(null);
    setChosen(new Set());
    downloadsApi
      .scan(minAgeDays)
      .then(setResult)
      .catch((e) => setError(String(e)))
      .finally(() => setScanning(false));
  }, []);

  const toggle = (path: string) =>
    setChosen((prev) => {
      const next = new Set(prev);
      if (!next.delete(path)) next.add(path);
      return next;
    });

  const close = () => {
    setPlan(null);
    setOutcome(null);
  };
  const fail = (e: unknown) => {
    close();
    setError(String(e));
  };

  const preview = (mode: CleanupMode) => {
    if (!result) return;
    setOutcome(null);
    downloadsApi
      .preview(result.scanId, [...chosen], mode)
      .then(setPlan)
      .catch(fail);
  };

  const execute = (confirmedPermanent: boolean) => {
    if (!plan) return;
    setExecuting(true);
    downloadsApi
      .execute(plan.planId, confirmedPermanent)
      .then((done) => {
        setOutcome(done);
        const gone = new Set(
          done.outcomes.filter((o) => REMOVED.includes(o.status)).map((o) => o.path),
        );
        setResult((prev) =>
          prev ? { ...prev, items: prev.items.filter((i) => !gone.has(i.path)) } : prev,
        );
        setChosen(new Set());
      })
      .catch(fail)
      .finally(() => setExecuting(false));
  };

  return {
    result,
    scanning,
    error,
    setError,
    chosen,
    setChosen,
    toggle,
    plan,
    outcome,
    executing,
    scan,
    preview,
    execute,
    close,
  };
}
