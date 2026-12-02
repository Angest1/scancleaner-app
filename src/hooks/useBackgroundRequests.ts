import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import type { NavPage } from "../components/AppHeader";
import { type AppSettings, api } from "../lib/ipc";
import type { BackgroundPrompt } from "../lib/ipcBackgroundTypes";
import { requestExplorerFolder } from "../lib/ipcHistory";

/** Pages and questions the tray or the window buttons ask to show. */
export function useBackgroundRequests(
  onPage: (page: NavPage) => void,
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
        if (req.folder) requestExplorerFolder(req.folder.slice(0, 3), req.folder);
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
    // A view of the window asking for another page (see `requestExplorerFolder`).
    const onWindowPage = (ev: Event) => onPage((ev as CustomEvent<NavPage>).detail);
    window.addEventListener("scancleaner:page", onWindowPage);
    return () => {
      window.removeEventListener("scancleaner:page", onWindowPage);
      gone = true;
      for (const off of unsubs) off();
    };
  }, [onPage, onSettings]);

  return { prompt, clearPrompt: () => setPrompt(null) };
}
