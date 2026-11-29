import { useEffect, useState } from "react";
import { formatBytes } from "../../lib/format";
import { api } from "../../lib/ipc";
import type { CleanProfile, ScheduledPreview } from "../../lib/ipcScheduledTypes";
import { describeConditions, describeSchedule, formatDateTime } from "../../lib/scheduledFormat";
import { Badge } from "../ui/Badge";
import { Button } from "../ui/Button";
import { AlertBanner } from "../ui/Feedback";
import { Modal } from "../ui/Modal";

interface PreviewModalProps {
  profile: CleanProfile;
  /** When present, the preview is the confirmation to register the task. */
  onConfirm?: () => Promise<void>;
  onEdit?: () => void;
  onClose: () => void;
}

export function PreviewModal({ profile, onConfirm, onEdit, onClose }: PreviewModalProps) {
  const [preview, setPreview] = useState<ScheduledPreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let alive = true;
    setPreview(null);
    setError(null);
    api
      .scheduledPreview(profile)
      .then((p) => alive && setPreview(p))
      .catch((e) => alive && setError(String(e)));
    return () => {
      alive = false;
    };
  }, [profile]);

  const confirm = () => {
    if (!onConfirm) return;
    setBusy(true);
    setError(null);
    onConfirm()
      .catch((e) => setError(String(e)))
      .finally(() => setBusy(false));
  };

  return (
    <Modal
      title={onConfirm ? "Activar la limpieza programada" : `Vista previa: ${profile.nombre}`}
      subtitle={`${profile.nombre} · ${describeSchedule(profile.programacion)}`}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{onConfirm ? "Cancelar" : "Cerrar"}</Button>
          {onEdit && <Button onClick={onEdit}>Editar perfil</Button>}
          {onConfirm && (
            <Button variant="primary" disabled={busy || !preview} onClick={confirm}>
              {busy ? "Activando…" : "Activar y registrar la tarea"}
            </Button>
          )}
        </>
      }
    >
      {error && <AlertBanner tone="danger">{error}</AlertBanner>}
      <div className="flex flex-wrap gap-1.5">
        {describeConditions(profile).map((c) => (
          <Badge key={c}>{c}</Badge>
        ))}
      </div>
      {!preview ? (
        !error && (
          <output className="text-[12.5px] text-fg-secondary">Calculando desde el índice…</output>
        )
      ) : (
        <>
          <dl className="m-0 grid grid-cols-1 sm:grid-cols-3 gap-3">
            <Figure label="Se liberaría hoy" value={formatBytes(preview.estimatedBytes)} />
            <Figure label="Próxima ejecución" value={formatDateTime(preview.nextRun)} />
            <Figure label="Para revisar a mano" value={formatBytes(preview.reviewBytes)} />
          </dl>
          <ul className="m-0 p-0 list-none rounded-[10px] border border-border-subtle overflow-hidden">
            {preview.rules.map((r) => (
              <li
                key={r.ruleId}
                className="px-3 py-2 border-b border-border-subtle last:border-b-0 flex items-start justify-between gap-3 text-[12.5px]"
              >
                <div className="min-w-0">
                  <div className={r.skipped ? "text-fg-secondary" : "text-fg-primary"}>
                    {r.nombre}
                  </div>
                  <div className="text-[11.5px] text-fg-secondary">
                    {r.skipped ??
                      `${r.items.toLocaleString("es-ES")} ${r.items === 1 ? "elemento" : "elementos"}`}
                  </div>
                </div>
                <div className="shrink-0 text-right">
                  {r.skipped ? (
                    <Badge>No se ejecuta</Badge>
                  ) : (
                    <span className="mono text-fg-primary">
                      {r.upperBound && <span className="text-fg-secondary font-sans">hasta </span>}
                      {formatBytes(r.bytes)}
                    </span>
                  )}
                </div>
              </li>
            ))}
          </ul>
          {preview.rules.some((r) => r.upperBound) && (
            <p className="m-0 text-[11.5px] text-fg-secondary">
              «Hasta» es el tamaño del caché: su herramienta decide qué poda, así que no se suma al
              total.
            </p>
          )}
        </>
      )}
    </Modal>
  );
}

function Figure({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-[10px] bg-canvas border border-border-subtle px-3 py-2.5">
      <dt className="text-[11.5px] text-fg-secondary">{label}</dt>
      <dd className="m-0 mt-0.5 text-[15px] font-semibold text-fg-primary tabular">{value}</dd>
    </div>
  );
}
