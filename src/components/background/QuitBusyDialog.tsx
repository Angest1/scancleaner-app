import { useTranslation } from "react-i18next";
import type { QuitChoice } from "../../lib/ipcBackgroundTypes";
import { Button } from "../ui/Button";
import { Modal } from "../ui/Modal";

export function QuitBusyDialog({ onChoose }: { onChoose: (choice: QuitChoice) => void }) {
  const { t } = useTranslation();
  return (
    <Modal
      title={t("background.quitBusy.title")}
      maxWidthClass="max-w-[560px]"
      onClose={() => onChoose("cancel")}
      footer={
        <div className="flex items-center justify-end flex-wrap gap-2">
          <Button onClick={() => onChoose("cancel")}>{t("common.cancel")}</Button>
          <Button onClick={() => onChoose("stop")}>{t("background.quitBusy.stop")}</Button>
          <Button variant="primary" onClick={() => onChoose("wait")}>
            {t("background.quitBusy.wait")}
          </Button>
        </div>
      }
    >
      <p className="m-0 text-[12.5px] text-fg-secondary text-pretty">
        {t("background.quitBusy.body")}
      </p>
    </Modal>
  );
}
