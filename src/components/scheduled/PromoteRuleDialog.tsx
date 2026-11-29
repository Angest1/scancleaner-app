import { useState } from "react";
import type { ScheduledCatalogRule } from "../../lib/ipcScheduledTypes";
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
  const [understood, setUnderstood] = useState(false);
  return (
    <Modal
      title={`Automatizar «${rule.nombre}»`}
      maxWidthClass="max-w-[560px]"
      onClose={onCancel}
      footer={
        <>
          <Button onClick={onCancel}>Cancelar</Button>
          <Button variant="danger" disabled={!understood} onClick={onConfirm}>
            Automatizar esta regla
          </Button>
        </>
      }
    >
      <AlertBanner tone="warning">
        Esta regla es de nivel «revisar»: puede borrar cosas que todavía necesitas. Al automatizarla
        se ejecutará sin que revises cada elemento, y lo que borre no pasa por la Papelera.
      </AlertBanner>
      <p className="m-0 text-[12.5px] text-fg-secondary">
        {ageHours
          ? `Solo se borrará lo que lleve más de ${Math.ceil(ageHours / 24)} días sin modificar.`
          : "Esta regla no tiene un filtro de antigüedad."}
        {rule.comoRegenerar && ` Cómo recuperarlo: ${rule.comoRegenerar}`}
      </p>
      <CheckRow
        label="Entiendo el riesgo y quiero automatizar solo esta regla en este perfil"
        checked={understood}
        onChange={setUnderstood}
      />
    </Modal>
  );
}
