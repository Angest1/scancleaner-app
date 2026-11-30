import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { type AppSettings, api } from "../lib/ipc";
import type { BackgroundPrompt, BackgroundRequest } from "../lib/ipcBackgroundTypes";

/** Pages and questions the tray or the window buttons ask to show. */
export function useBackgroundRequests(
  onPage: (page: NonNullable<BackgroundRequest["page"]>) => void,
  onSettings: (settings: AppSettings) => void,
) {
  const [prompt, setPrompt] = useState<BackgroundPrompt | null>(null);

  useEffect(() => {
    let gone = false;
    const unsubs: (() => void)[] = [];
    const keep = (off: () => void) => {
      if (gone) off();
      else unsubs.push(off);
    };
    const take = () =>
      api.backgroundTakeRequest().then((req) => {
        if (req.page) onPage(req.page);
        if (req.prompt) setPrompt(req.prompt);
      });
    const register = async () => {
      try {
        keep(await listen("background-request", () => void take().catch(() => {})));
        keep(await listen<AppSettings>("settings-changed", (ev) => onSettings(ev.payload)));
        // The window may have been opened for this.
        await take();
      } catch {
        // Non-Tauri browser preview
      }
    };
    void register();
    return () => {
      gone = true;
      for (const off of unsubs) off();
    };
  }, [onPage, onSettings]);

  return { prompt, clearPrompt: () => setPrompt(null) };
}
