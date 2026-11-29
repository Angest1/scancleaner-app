import { useRef, useState } from "react";
import { formatBytes } from "../../lib/format";
import { api } from "../../lib/ipc";
import type { PreinstalledApp, PreinstalledRemoval } from "../../lib/ipcScheduledTypes";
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
      title={`Desinstalar ${apps.length} ${apps.length === 1 ? "app" : "apps"}`}
      subtitle={`${formatBytes(total)} · solo para tu usuario`}
      maxWidthClass="max-w-[560px]"
      onClose={close}
      footer={
        <>
          <Button onClick={close}>{phase === "removing" ? "Cerrar" : "Cancelar"}</Button>
          <Button
            variant="danger"
            disabled={working}
            onClick={phase === "restore_failed" ? remove : start}
          >
            {phase === "restore"
              ? "Creando el punto…"
              : phase === "removing"
                ? "Desinstalando…"
                : phase === "restore_failed"
                  ? "Continuar sin punto de restauración"
                  : "Desinstalar"}
          </Button>
        </>
      }
    >
      {phase === "restore_failed" ? (
        <AlertBanner tone="warning">
          No se creó el punto de restauración. {error} Puedes continuar sin él o cancelar.
        </AlertBanner>
      ) : (
        error && <AlertBanner tone="danger">{error}</AlertBanner>
      )}
      <ul className="m-0 pl-4 list-disc text-[12.5px] text-fg-primary">
        {apps.map((a) => (
          <li key={a.fullName}>{a.name}</li>
        ))}
      </ul>
      <p className="m-0 text-[12px] text-fg-secondary">
        Sus datos en tu usuario se pierden. Windows puede reinstalarlas en una actualización.
      </p>
      <CheckRow
        label="Crear antes un punto de restauración del sistema"
        hint="Windows pedirá permiso de administrador."
        checked={restorePoint}
        disabled={phase !== "confirm"}
        onChange={setRestorePoint}
      />
    </Modal>
  );
}
