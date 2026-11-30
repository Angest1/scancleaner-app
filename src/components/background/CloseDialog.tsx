import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../ui/Button";
import { CheckRow } from "../ui/FormFields";
import { Modal } from "../ui/Modal";

interface CloseDialogProps {
  onChoose: (toTray: boolean, remember: boolean) => void;
  onCancel: () => void;
}

export function CloseDialog({ onChoose, onCancel }: CloseDialogProps) {
  const { t } = useTranslation();
  const [remember, setRemember] = useState(true);
  return (
    <Modal
      title={t("background.close.title")}
      maxWidthClass="max-w-[480px]"
      onClose={onCancel}
      footer={
        <>
          <Button onClick={() => onChoose(false, remember)}>{t("background.exit")}</Button>
          <Button variant="primary" onClick={() => onChoose(true, remember)}>
            {t("background.minimize")}
          </Button>
        </>
      }
    >
      <p className="m-0 text-[12.5px] text-fg-secondary text-pretty">
        {t("background.close.body")}
      </p>
      <CheckRow
        label={t("background.close.remember")}
        hint={t("background.close.rememberHint")}
        checked={remember}
        onChange={setRemember}
      />
    </Modal>
  );
}
