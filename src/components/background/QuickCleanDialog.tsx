import { Trans, useTranslation } from "react-i18next";
import { formatBytes } from "../../lib/format";
import { Button } from "../ui/Button";
import { Modal } from "../ui/Modal";

interface QuickCleanDialogProps {
  bytes: number;
  onConfirm: () => void;
  onCancel: () => void;
}

export function QuickCleanDialog({ bytes, onConfirm, onCancel }: QuickCleanDialogProps) {
  const { t } = useTranslation();
  return (
    <Modal
      title={t("background.quickClean.title")}
      maxWidthClass="max-w-[480px]"
      onClose={onCancel}
      footer={
        <>
          <Button onClick={onCancel}>{t("common.cancel")}</Button>
          <Button variant="primary" onClick={onConfirm}>
            {t("background.quickClean.clean")}
          </Button>
        </>
      }
    >
      <p className="m-0 text-[12.5px] text-fg-secondary text-pretty">
        <Trans
          i18nKey="background.quickClean.body"
          values={{ size: formatBytes(bytes) }}
          components={{ b: <strong className="text-fg-primary" /> }}
        />
      </p>
    </Modal>
  );
}
