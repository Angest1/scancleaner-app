import { useEffect, useState } from "react";
import { type GrowthMap, growthKey } from "../lib/growthColors";
import { api } from "../lib/ipc";
import { clearExplorerFolder, historyApi, peekExplorerFolder } from "../lib/ipcHistory";

/**
 * What the treemap needs from the history: the change of every recorded folder of the drive since
 * the day before (`null` while off or if there is nothing to compare with).
 */
export function useGrowthMap(driveRoot: string | null, enabled: boolean, revision: number) {
  const [growth, setGrowth] = useState<GrowthMap | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `revision` only asks for a new read
  useEffect(() => {
    if (!enabled || !driveRoot) {
      setGrowth(null);
      return;
    }
    let current = true;
    historyApi
      .growthMap(driveRoot, { kind: "yesterday" })
      .then((rows) => {
        if (!current) return;
        setGrowth(
          rows.length > 0 ? new Map(rows.map((r) => [growthKey(r.path), r.deltaBytes])) : null,
        );
      })
      .catch(() => current && setGrowth(null));
    return () => {
      current = false;
    };
  }, [driveRoot, enabled, revision]);
  return growth;
}

/** Opens the folder the Changes view asked for, switching drive first if it is another one. */
export function useRequestedFolder(
  activeRoot: string | null,
  openNode: (id: number) => void,
  selectDrive: (root: string) => void,
) {
  useEffect(() => {
    const wanted = peekExplorerFolder();
    if (!wanted || !activeRoot) return;
    if (wanted.root.toUpperCase() !== activeRoot.toUpperCase()) {
      selectDrive(wanted.root);
      return;
    }
    clearExplorerFolder();
    api
      .resolveValidNode(wanted.path, activeRoot)
      .then(([id]) => openNode(id))
      .catch(() => {});
  }, [activeRoot, openNode, selectDrive]);
}
