import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { formatBytes } from "../../lib/format";
import { api } from "../../lib/ipc";
import type { PreinstalledApp, PreinstalledRemoval } from "../../lib/ipcScheduledTypes";
import { tx } from "../../lib/messages";
import { Button } from "../ui/Button";
import { AlertBanner } from "../ui/Feedback";
import { CheckRow } from "../ui/FormFields";
import { Modal } from "../ui/Modal";

type Phase = "confirm" | "restore" | "restore_failed" | "removing";

interface RemovePreinstalledModalProps {
  apps: PreinstalledApp[];
  onClose: () => void;
  onRemoved: (results: PreinstalledRemoval[]) => void;
  onFailed: (message: string) => void;
}

export function RemovePreinstalledModal({
  apps,
  onClose,
  onRemoved,
  onFailed,
}: RemovePreinstalledModalProps) {
  const { t } = useTranslation();
  const [restorePoint, setRestorePoint] = useState(true);
  const [phase, setPhase] = useState<Phase>("confirm");
  const [error, setError] = useState<string | null>(null);
  const closedRef = useRef(false);

  const remove = async () => {
    setPhase("removing");
    setError(null);
    try {
      onRemoved(await api.preinstalledRemove(apps.map((a) => a.fullName)));
    } catch (e) {
      if (closedRef.current) onFailed(String(e));
      setError(String(e));
      setPhase("confirm");
    }
  };

  const start = async () => {
    if (!restorePoint) return remove();
    setPhase("restore");
    setError(null);
    try {
      await api.createRestorePoint();
    } catch (e) {
      setError(String(e));
      setPhase("restore_failed");
      return;
    }
    // Closing while the point is created cancels the batch.
    if (!closedRef.current) await remove();
  };

  const close = () => {
    closedRef.current = true;
    onClose();
  };

  const working = phase === "restore" || phase === "removing";
  const total = apps.reduce((sum, a) => sum + (a.sizeBytes ?? 0), 0);
  return (
    <Modal
      title={t("preinstalled.modal.title", { count: apps.length })}
      subtitle={t("preinstalled.modal.subtitle", { total: formatBytes(total) })}
      maxWidthClass="max-w-[560px]"
      onClose={close}
      footer={
        <>
          <Button onClick={close}>
            {phase === "removing" ? t("common.close") : t("common.cancel")}
          </Button>
          <Button
            variant="danger"
            disabled={working}
            onClick={phase === "restore_failed" ? remove : start}
          >
            {phase === "restore"
              ? t("preinstalled.modal.creatingPoint")
              : phase === "removing"
                ? t("preinstalled.modal.uninstalling")
                : phase === "restore_failed"
                  ? t("preinstalled.modal.continueWithout")
                  : t("preinstalled.modal.uninstall")}
          </Button>
        </>
      }
    >
      {phase === "restore_failed" ? (
        <AlertBanner tone="warning">
          {t("preinstalled.modal.pointFailed", { error: tx(error) })}
        </AlertBanner>
      ) : (
        error && <AlertBanner tone="danger">{tx(error)}</AlertBanner>
      )}
      <ul className="m-0 pl-4 list-disc text-[12.5px] text-fg-primary">
        {apps.map((a) => (
          <li key={a.fullName}>{a.name}</li>
        ))}
      </ul>
      <p className="m-0 text-[12px] text-fg-secondary">{t("preinstalled.modal.dataLost")}</p>
      <CheckRow
        label={t("preinstalled.modal.createPoint")}
        hint={t("preinstalled.modal.createPointHint")}
        checked={restorePoint}
        disabled={phase !== "confirm"}
        onChange={setRestorePoint}
      />
    </Modal>
  );
}
