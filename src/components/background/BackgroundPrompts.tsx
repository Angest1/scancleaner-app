import { useTranslation } from "react-i18next";
import { api } from "../../lib/ipc";
import type { BackgroundPrompt } from "../../lib/ipcBackgroundTypes";
import { CloseDialog } from "./CloseDialog";
import { QuickCleanDialog } from "./QuickCleanDialog";
import { QuitBusyDialog } from "./QuitBusyDialog";

interface BackgroundPromptsProps {
  prompt: BackgroundPrompt | null;
  onDone: () => void;
  onToast: (msg: string) => void;
}

export function BackgroundPrompts({ prompt, onDone, onToast }: BackgroundPromptsProps) {
  const { t } = useTranslation();
  const run = (action: Promise<void>, done?: string) => {
    onDone();
    action.then(() => done && onToast(done)).catch((e) => onToast(String(e)));
  };

  switch (prompt?.kind) {
    case "close":
      return (
        <CloseDialog
          onChoose={(toTray, remember) => run(api.backgroundCloseChoice(toTray, remember))}
          onCancel={onDone}
        />
      );
    case "quit_busy":
      return (
        <QuitBusyDialog
          onChoose={(choice) =>
            run(
              api.backgroundQuitChoice(choice),
              choice === "cancel" ? undefined : t("background.closingWhenDone"),
            )
          }
        />
      );
    case "quick_clean":
      return (
        <QuickCleanDialog
          bytes={prompt.bytes}
          onConfirm={() => run(api.backgroundQuickClean(), t("background.quickCleanRunning"))}
          onCancel={onDone}
        />
      );
    default:
      return null;
  }
}
