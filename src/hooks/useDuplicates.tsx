import { listen } from "@tauri-apps/api/event";
import {
  type ReactNode,
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import { type DuplicateProgress, type DuplicateResult, duplicatesApi } from "../lib/ipcDuplicates";

function useDuplicateScan() {
  const [scanning, setScanning] = useState(false);
  const [progress, setProgress] = useState<DuplicateProgress | null>(null);
  const [result, setResult] = useState<DuplicateResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const run = useRef(0);

  useEffect(() => {
    let off: (() => void) | null = null;
    let active = true;
    listen<DuplicateProgress>("duplicates-progress", (ev) => {
      if (active) setProgress(ev.payload);
    })
      .then((fn) => {
        if (active) off = fn;
        else fn();
      })
      .catch(() => {});
    return () => {
      active = false;
      off?.();
    };
  }, []);

  const scan = useCallback((roots: string[], minBytes: number) => {
    run.current += 1;
    const mine = run.current;
    setScanning(true);
    setProgress(null);
    setError(null);
    duplicatesApi
      .scan(roots, minBytes)
      .then((r) => {
        if (mine === run.current && !r.cancelled) setResult(r);
      })
      .catch((e) => {
        if (mine === run.current) setError(String(e));
      })
      .finally(() => {
        if (mine === run.current) setScanning(false);
      });
  }, []);

  const cancel = useCallback(() => {
    duplicatesApi.cancel().catch(() => {});
  }, []);

  const refresh = useCallback(() => {
    if (!result) return;
    duplicatesApi
      .result(result.scanId)
      .then(setResult)
      .catch((e) => setError(String(e)));
  }, [result]);

  return { scanning, progress, result, error, setError, scan, cancel, refresh };
}

const Context = createContext<ReturnType<typeof useDuplicateScan> | null>(null);

/** Around the app, so a scan goes on and its results stay while the user is in another view. */
export function DuplicatesProvider({ children }: { children: ReactNode }) {
  return <Context.Provider value={useDuplicateScan()}>{children}</Context.Provider>;
}

export function useDuplicates() {
  const value = useContext(Context);
  if (!value) throw new Error("DuplicatesProvider is missing");
  return value;
}
