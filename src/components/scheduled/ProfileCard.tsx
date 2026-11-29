import { Eye, Pause, Pencil, Play, Trash2 } from "lucide-react";
import { useState } from "react";
import { formatBytes } from "../../lib/format";
import type {
  CleanProfile,
  ScheduledState,
  ScheduledTaskStatus,
} from "../../lib/ipcScheduledTypes";
import {
  OUTCOME,
  describeConditions,
  describeSchedule,
  formatDateTime,
} from "../../lib/scheduledFormat";
import { Badge } from "../ui/Badge";
import { Button } from "../ui/Button";
import { AlertBanner } from "../ui/Feedback";
import { CheckRow } from "../ui/FormFields";

interface ProfileCardProps {
  profile: CleanProfile;
  state: ScheduledState;
  busy: boolean;
  onRunNow: () => void;
  onPause: (paused: boolean) => void;
  onPreview: () => void;
  onEdit: () => void;
  onDelete: () => void;
  onElevated: (enabled: boolean) => void;
}

export function ProfileCard({
  profile,
  state,
  busy,
  onRunNow,
  onPause,
  onPreview,
  onEdit,
  onDelete,
  onElevated,
}: ProfileCardProps) {
  const [confirmDelete, setConfirmDelete] = useState(false);
  const tasks = state.tasks.filter((t) => t.profileId === profile.id);
  const userTask = tasks.find((t) => !t.elevated);
  const elevatedTask = tasks.find((t) => t.elevated);
  const last = state.lastRuns.find((r) => r.profileId === profile.id)?.run;
  const conditions = describeConditions(profile);

  return (
    <article
      aria-label={profile.nombre}
      className="rounded-[12px] border border-border-default bg-canvas p-3.5 flex flex-col gap-3"
    >
      <div className="flex items-start justify-between flex-wrap gap-2">
        <div className="min-w-0">
          <div className="flex items-center flex-wrap gap-2">
            <h3 className="m-0 text-[13.5px] font-semibold text-fg-primary">{profile.nombre}</h3>
            {profile.pausado ? (
              <Badge tone="warning">Pausado</Badge>
            ) : userTask?.registered ? (
              <Badge tone="success">Activo</Badge>
            ) : (
              <Badge tone="danger">Tarea no registrada</Badge>
            )}
          </div>
          <p className="m-0 mt-0.5 text-[12px] text-fg-secondary">
            {describeSchedule(profile.programacion)} · {profile.reglas.length} reglas
            {conditions.length > 0 && ` · ${conditions.join(" · ")}`}
          </p>
        </div>
        <div className="flex items-center flex-wrap gap-1.5">
          <Button size="sm" variant="primary" disabled={busy} onClick={onRunNow}>
            <Play size={12} aria-hidden="true" />
            Ejecutar ahora
          </Button>
          <Button size="sm" disabled={busy} onClick={() => onPause(!profile.pausado)}>
            {profile.pausado ? (
              <Play size={12} aria-hidden="true" />
            ) : (
              <Pause size={12} aria-hidden="true" />
            )}
            {profile.pausado ? "Reanudar" : "Pausar"}
          </Button>
        </div>
      </div>

      <dl className="m-0 grid grid-cols-2 sm:grid-cols-4 gap-3 text-[12px]">
        <Fact label="Próxima ejecución" value={nextRun(profile, userTask)} />
        <Fact
          label="Última ejecución"
          value={formatDateTime(last?.date ?? userTask?.lastRun ?? null)}
        />
        <div>
          <dt className="text-[11.5px] text-fg-secondary">Resultado</dt>
          <dd className="m-0 mt-0.5">
            {last ? (
              <Badge tone={OUTCOME[last.outcome].tone}>{OUTCOME[last.outcome].label}</Badge>
            ) : (
              "—"
            )}
          </dd>
        </div>
        <Fact
          label="Espacio liberado"
          value={last ? formatBytes(last.realFreedBytes ?? last.freedBytes) : "—"}
        />
      </dl>
      {last?.reason && <p className="m-0 text-[12px] text-fg-secondary">{last.reason}</p>}

      <div className="border-t border-border-subtle pt-3 flex flex-col gap-1.5">
        <CheckRow
          label="Tarea elevada para las reglas que requieren administrador"
          hint={
            state.elevated.available
              ? "Se crea aparte, con los privilegios más altos, y solo ejecuta esas reglas. Windows pedirá permiso una vez."
              : (state.elevated.reason ?? "No disponible.")
          }
          checked={profile.tareaElevada}
          // Turning it off is always possible.
          disabled={busy || (!state.elevated.available && !profile.tareaElevada)}
          onChange={onElevated}
        />
        {elevatedTask && (
          <p className="m-0 pl-6.5 text-[11.5px] text-fg-secondary">
            {elevatedTask.registered
              ? `Próxima: ${formatDateTime(elevatedTask.nextRun)}`
              : "La tarea elevada no está registrada."}
          </p>
        )}
      </div>

      <div className="flex items-center flex-wrap gap-1.5">
        <Button size="sm" variant="ghost" disabled={busy} onClick={onPreview}>
          <Eye size={12} aria-hidden="true" />
          Vista previa
        </Button>
        <Button size="sm" variant="ghost" disabled={busy} onClick={onEdit}>
          <Pencil size={12} aria-hidden="true" />
          Editar
        </Button>
        <Button
          size="sm"
          variant="ghost"
          disabled={busy || confirmDelete}
          onClick={() => setConfirmDelete(true)}
        >
          <Trash2 size={12} aria-hidden="true" />
          Eliminar perfil
        </Button>
      </div>
      {confirmDelete && (
        <AlertBanner
          tone="warning"
          action={
            <div className="flex gap-1.5">
              <Button size="sm" onClick={() => setConfirmDelete(false)}>
                Cancelar
              </Button>
              <Button size="sm" variant="danger" disabled={busy} onClick={onDelete}>
                Eliminar
              </Button>
            </div>
          }
        >
          Se eliminarán el perfil y sus tareas de Windows. El historial se conserva.
        </AlertBanner>
      )}
    </article>
  );
}

function nextRun(profile: CleanProfile, task: ScheduledTaskStatus | undefined): string {
  if (profile.pausado) return "En pausa";
  if (task?.nextRun) return formatDateTime(task.nextRun);
  return profile.programacion.tipo === "inicio_sesion" ||
    profile.programacion.tipo === "inactividad"
    ? describeSchedule(profile.programacion)
    : "—";
}

function Fact({ label, value }: { label: string; value: string }) {
  return (
    <div className="min-w-0">
      <dt className="text-[11.5px] text-fg-secondary">{label}</dt>
      <dd className="m-0 mt-0.5 text-fg-primary tabular">{value}</dd>
    </div>
  );
}
