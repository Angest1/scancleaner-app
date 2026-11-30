import { useEffect, useState } from "react";

const ENTRANCE_MS = 700;

/**
 * Class for a long list while it enters: the first time there is something to show and each time
 * `key` changes. Afterwards rows mounted by scrolling, searching or sorting do not animate.
 */
export function useEntrance(ready: boolean, key = ""): string {
  const [entered, setEntered] = useState<string | null>(null);

  useEffect(() => {
    if (!ready) return;
    const timer = window.setTimeout(() => setEntered(key), ENTRANCE_MS);
    return () => window.clearTimeout(timer);
  }, [ready, key]);

  return ready && entered !== key ? "sc-rows-enter" : "";
}
