import { listen } from "@tauri-apps/api/event";
import { type ReactNode, createContext, useCallback, useContext, useEffect, useState } from "react";
import {
  type CompressPreview,
  type CompressProgress,
  type CompressResult,
  nativeToolsApi,
} from "../lib/ipcNativeTools";
import { tx } from "../lib/messages";

export type CompressStage = "loading" | "preview" | "running" | "done" | "refused";

interface Session {
  path: string;
  stage: CompressStage;
  preview: CompressPreview | null;
  result: CompressResult | null;
  error: string | null;
  progress: CompressProgress | null;
  understood: boolean;
  /** Closing while it runs hides the window but not the job. */
  minimized: boolean;
}

function useCompress() {
  const [session, setSession] = useState<Session | null>(null);
  const path = session?.path;
  const running = session?.stage === "running";
  const patch = useCallback((p: Partial<Session>) => {
    setSession((s) => (s ? { ...s, ...p } : s));
  }, []);

  /** A job that runs, or one whose result was not closed, is shown again, never replaced. */
  const open = useCallback((next: string) => {
    setSession((s) => {
      if (s && (s.stage === "running" || s.stage === "done")) return { ...s, minimized: false };
      return {
        path: next,
        stage: "loading",
        preview: null,
        result: null,
        error: null,
        progress: null,
        understood: false,
        minimized: false,
      };
    });
  }, []);

  const loading = session?.stage === "loading";
  useEffect(() => {
    if (!loading || !path) return;
    let live = true;
    nativeToolsApi
      .compressPreview(path)
      .then((preview) => live && patch({ preview, stage: "preview" }))
      .catch((e) => live && patch({ error: tx(e), stage: "refused" }));
    return () => {
      live = false;
    };
  }, [loading, path, patch]);

  useEffect(() => {
    if (!running || !path) return;
    let off: (() => void) | undefined;
    let live = true;
    void listen<CompressProgress>("native-compress-progress", (ev) => {
      if (live && ev.payload.path === path) patch({ progress: ev.payload });
    }).then((fn) => {
      if (live) off = fn;
      else fn();
    });
    return () => {
      live = false;
      off?.();
    };
  }, [running, path, patch]);

  const run = useCallback(() => {
    if (!path) return;
    patch({ stage: "running", minimized: false, progress: null });
    nativeToolsApi
      .compressExecute(path)
      .then((result) => patch({ result, stage: "done", minimized: false }))
      .catch((e) => patch({ error: tx(e), stage: "refused", minimized: false }));
  }, [path, patch]);

  return {
    session,
    open,
    run,
    cancel: () => void nativeToolsApi.compressCancel(),
    close: () => setSession(null),
    minimize: () => patch({ minimized: true }),
    restore: () => patch({ minimized: false }),
    setUnderstood: (understood: boolean) => patch({ understood }),
  };
}

const Context = createContext<ReturnType<typeof useCompress> | null>(null);

/** Around the app, so a compression and its result outlive the page that started it. */
export function CompressProvider({ children }: { children: ReactNode }) {
  return <Context.Provider value={useCompress()}>{children}</Context.Provider>;
}

export function useCompressFolder() {
  const value = useContext(Context);
  if (!value) throw new Error("CompressProvider is missing");
  return value;
}
