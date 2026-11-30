import { useState } from "react";
import { useTranslation } from "react-i18next";
import { type DriveInfo, api } from "../../lib/ipc";
import type { CleanProfile, ScheduledCatalogRule } from "../../lib/ipcScheduledTypes";
import { tx } from "../../lib/messages";
import { Button } from "../ui/Button";
import { AlertBanner } from "../ui/Feedback";
import { FieldGroup, INPUT_CLASS } from "../ui/FormFields";
import { Modal } from "../ui/Modal";
import { PromoteRuleDialog } from "./PromoteRuleDialog";
import { RuleFields } from "./RuleFields";
import { ConditionFields, DriveAndNotifyFields, ScheduleFields } from "./ScheduleFields";

interface ProfileEditorModalProps {
  initial: CleanProfile;
  stored: CleanProfile | null;
  catalog: ScheduledCatalogRule[];
  drives: DriveInfo[];
  saveLabel: string;
  onSave: (profile: CleanProfile) => Promise<void>;
  onStoredChange: () => void;
  onClose: () => void;
}

export function ProfileEditorModal({
  initial,
  stored,
  catalog,
  drives,
  saveLabel,
  onSave,
  onStoredChange,
  onClose,
}: ProfileEditorModalProps) {
  const { t } = useTranslation();
  const [draft, setDraft] = useState(initial);
  const [promoting, setPromoting] = useState<ScheduledCatalogRule | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const run = (action: () => Promise<unknown>, after?: () => void) => {
    setBusy(true);
    setError(null);
    action()
      .then(() => after?.())
      .catch((e) => setError(String(e)))
      .finally(() => setBusy(false));
  };

  const promote = (rule: ScheduledCatalogRule, promoted: boolean) =>
    run(
      () => api.scheduledSetPromotion(draft.id, rule.id, promoted, promoted),
      () => onStoredChange(),
    );

  if (promoting) {
    const saved = stored?.reglas.find((r) => r.ruleId === promoting.id);
    return (
      <PromoteRuleDialog
        rule={promoting}
        ageHours={saved?.antiguedadMinHoras ?? promoting.defaultAgeHours}
        onCancel={() => setPromoting(null)}
        onConfirm={() => {
          promote(promoting, true);
          setPromoting(null);
        }}
      />
    );
  }

  return (
    <Modal
      title={t("scheduled.editor.title")}
      subtitle={t("scheduled.editor.subtitle")}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="primary" disabled={busy} onClick={() => run(() => onSave(draft))}>
            {saveLabel}
          </Button>
        </>
      }
    >
      {error && <AlertBanner tone="danger">{tx(error)}</AlertBanner>}
      <FieldGroup title={t("scheduled.editor.name")}>
        <input
          type="text"
          aria-label={t("scheduled.editor.profileName")}
          maxLength={60}
          className={`${INPUT_CLASS} w-full max-w-[360px]`}
          value={draft.nombre}
          onChange={(e) => setDraft({ ...draft, nombre: e.target.value })}
        />
      </FieldGroup>
      <ScheduleFields profile={draft} onChange={setDraft} />
      <ConditionFields profile={draft} onChange={setDraft} />
      <DriveAndNotifyFields profile={draft} drives={drives} onChange={setDraft} />
      <RuleFields
        profile={draft}
        stored={stored}
        catalog={catalog}
        busy={busy}
        onChange={setDraft}
        onPromote={setPromoting}
        onDemote={(rule) => promote(rule, false)}
      />
    </Modal>
  );
}
