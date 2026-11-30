import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef } from "react";

/** Runs `action` on the focus event the app already emits when its window comes back. */
export function useOnWindowFocus(action: () => void) {
  const latest = useRef(action);
  latest.current = action;

  useEffect(() => {
    let active = true;
    let stop: (() => void) | null = null;
    Promise.resolve()
      .then(() => listen("window-focused", () => latest.current()))
      .then((fn) => {
        if (active) stop = fn;
        else fn();
      })
      .catch(() => {
        // Non-Tauri browser preview
      });
    return () => {
      active = false;
      stop?.();
    };
  }, []);
}
