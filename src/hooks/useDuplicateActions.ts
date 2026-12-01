import { useState } from "react";
import type { CleanupMode, CleanupPlan, CleanupResult } from "../lib/ipc";
import { type DuplicateSelection, type HardlinkPlan, duplicatesApi } from "../lib/ipcDuplicates";

/** Preview and execution of the two actions. `onDone` runs when something may have changed. */
export function useDuplicateActions(
  scanId: number | null,
  selection: DuplicateSelection[],
  onDone: () => void,
  onError: (message: string) => void,
) {
  const [plan, setPlan] = useState<CleanupPlan | null>(null);
  const [linkPlan, setLinkPlan] = useState<HardlinkPlan | null>(null);
  const [result, setResult] = useState<CleanupResult | null>(null);
  const [executing, setExecuting] = useState(false);

  const close = () => {
    setPlan(null);
    setLinkPlan(null);
    setResult(null);
  };
  const fail = (e: unknown) => {
    close();
    onError(String(e));
  };
  const preview = (mode: CleanupMode) => {
    if (scanId === null) return;
    setResult(null);
    duplicatesApi.preview(scanId, selection, mode).then(setPlan).catch(fail);
  };
  const previewLinks = () => {
    if (scanId === null) return;
    setResult(null);
    duplicatesApi.hardlinkPreview(scanId, selection).then(setLinkPlan).catch(fail);
  };
  const run = (call: Promise<CleanupResult>) => {
    setExecuting(true);
    call
      .then(setResult)
      .catch(fail)
      .finally(() => {
        setExecuting(false);
        onDone();
      });
  };
  const execute = (confirmedPermanent: boolean) => {
    if (plan) run(duplicatesApi.execute(plan.planId, confirmedPermanent));
  };
  const executeLinks = () => {
    if (linkPlan) run(duplicatesApi.hardlinkExecute(linkPlan.planId, true));
  };

  return {
    plan,
    linkPlan,
    result,
    executing,
    preview,
    previewLinks,
    execute,
    executeLinks,
    close,
  };
}
