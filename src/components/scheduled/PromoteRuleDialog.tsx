import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { ScheduledCatalogRule } from "../../lib/ipcScheduledTypes";
import { tx } from "../../lib/messages";
import { Button } from "../ui/Button";
import { AlertBanner } from "../ui/Feedback";
import { CheckRow } from "../ui/FormFields";
import { Modal } from "../ui/Modal";

interface PromoteRuleDialogProps {
  rule: ScheduledCatalogRule;
  ageHours: number | null;
  onConfirm: () => void;
  onCancel: () => void;
}

export function PromoteRuleDialog({ rule, ageHours, onConfirm, onCancel }: PromoteRuleDialogProps) {
  const { t } = useTranslation();
  const [understood, setUnderstood] = useState(false);
  return (
    <Modal
      title={t("scheduled.promote.title", { name: tx(rule.nombre) })}
      maxWidthClass="max-w-[560px]"
      onClose={onCancel}
      footer={
        <>
          <Button onClick={onCancel}>{t("common.cancel")}</Button>
          <Button variant="danger" disabled={!understood} onClick={onConfirm}>
            {t("scheduled.promote.confirm")}
          </Button>
        </>
      }
    >
      <AlertBanner tone="warning">{t("scheduled.promote.body")}</AlertBanner>
      <p className="m-0 text-[12.5px] text-fg-secondary">
        {ageHours
          ? t("scheduled.promote.ageFilter", { count: Math.ceil(ageHours / 24) })
          : t("scheduled.promote.noAgeFilter")}
        {rule.comoRegenerar && t("scheduled.promote.howToRecover", { how: tx(rule.comoRegenerar) })}
      </p>
      <CheckRow
        label={t("scheduled.promote.accept")}
        checked={understood}
        onChange={setUnderstood}
      />
    </Modal>
  );
}
