import "@fontsource/geist-sans/400.css";
import "@fontsource/geist-sans/500.css";
import "@fontsource/geist-sans/600.css";
import "@fontsource/geist-sans/700.css";
import "@fontsource/jetbrains-mono/400.css";
import "@fontsource/jetbrains-mono/500.css";
import "@fontsource/jetbrains-mono/600.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { QuickLookPanel } from "./components/preview/QuickLookPanel";
import { CompressFolderModal } from "./components/tools/CompressFolderModal";
import { CompressProvider } from "./hooks/useCompressFolder";
import { DuplicatesProvider } from "./hooks/useDuplicates";
import { QuickLookProvider } from "./hooks/useQuickLook";
import { BASE_LANGUAGE, setLanguage } from "./lib/i18n";
import { api } from "./lib/ipc";
import "./styles.css";

const rootEl = document.getElementById("root");
if (rootEl) {
  // Nothing is painted in a language that is about to change.
  api
    .getLanguage()
    .catch(() => BASE_LANGUAGE)
    .then(setLanguage)
    .finally(() => {
      createRoot(rootEl).render(
        <StrictMode>
          <DuplicatesProvider>
            <CompressProvider>
              <QuickLookProvider>
                <App />
                <CompressFolderModal />
                <QuickLookPanel />
              </QuickLookProvider>
            </CompressProvider>
          </DuplicatesProvider>
        </StrictMode>,
      );
    });
}
