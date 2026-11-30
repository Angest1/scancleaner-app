import type { TFunction } from "i18next";
import { Eye, Pause, Pencil, Play, Trash2 } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { formatBytes } from "../../lib/format";
import type {
  CleanProfile,
  ScheduledState,
  ScheduledTaskStatus,
} from "../../lib/ipcScheduledTypes";
import { tx } from "../../lib/messages";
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
  const { t } = useTranslation();
  const [confirmDelete, setConfirmDelete] = useState(false);
  const tasks = state.tasks.filter((s) => s.profileId === profile.id);
  const userTask = tasks.find((s) => !s.elevated);
  const elevatedTask = tasks.find((s) => s.elevated);
  const last = state.lastRuns.find((r) => r.profileId === profile.id)?.run;
  const conditions = describeConditions(profile);

  return (
    <article
      aria-label={tx(profile.nombre)}
      className="rounded-[12px] border border-border-default bg-canvas p-3.5 flex flex-col gap-3"
    >
      <div className="flex items-start justify-between flex-wrap gap-2">
        <div className="min-w-0">
          <div className="flex items-center flex-wrap gap-2">
            <h3 className="m-0 text-[13.5px] font-semibold text-fg-primary">
              {tx(profile.nombre)}
            </h3>
            {profile.pausado ? (
              <Badge tone="warning">{t("scheduled.card.paused")}</Badge>
            ) : userTask?.registered ? (
              <Badge tone="success">{t("scheduled.card.active")}</Badge>
            ) : (
              <Badge tone="danger">{t("scheduled.card.notRegistered")}</Badge>
            )}
          </div>
          <p className="m-0 mt-0.5 text-[12px] text-fg-secondary">
            {describeSchedule(profile.programacion)} ·{" "}
            {t("scheduled.card.rules", { count: profile.reglas.length })}
            {conditions.length > 0 && ` · ${conditions.join(" · ")}`}
          </p>
        </div>
        <div className="flex items-center flex-wrap gap-1.5">
          <Button size="sm" variant="primary" disabled={busy} onClick={onRunNow}>
            <Play size={12} aria-hidden="true" />
            {t("scheduled.card.runNow")}
          </Button>
          <Button size="sm" disabled={busy} onClick={() => onPause(!profile.pausado)}>
            {profile.pausado ? (
              <Play size={12} aria-hidden="true" />
            ) : (
              <Pause size={12} aria-hidden="true" />
            )}
            {profile.pausado ? t("scheduled.card.resume") : t("scheduled.card.pause")}
          </Button>
        </div>
      </div>

      <dl className="m-0 grid grid-cols-2 sm:grid-cols-4 gap-3 text-[12px]">
        <Fact label={t("scheduled.card.nextRun")} value={nextRun(profile, userTask, t)} />
        <Fact
          label={t("scheduled.card.lastRun")}
          value={formatDateTime(last?.date ?? userTask?.lastRun ?? null)}
        />
        <div>
          <dt className="text-[11.5px] text-fg-secondary">{t("scheduled.card.result")}</dt>
          <dd className="m-0 mt-0.5">
            {last ? (
              <Badge tone={OUTCOME[last.outcome].tone}>{t(OUTCOME[last.outcome].label)}</Badge>
            ) : (
              "—"
            )}
          </dd>
        </div>
        <Fact
          label={t("scheduled.card.freed")}
          value={last ? formatBytes(last.realFreedBytes ?? last.freedBytes) : "—"}
        />
      </dl>
      {last?.reason && <p className="m-0 text-[12px] text-fg-secondary">{tx(last.reason)}</p>}

      <div className="border-t border-border-subtle pt-3 flex flex-col gap-1.5">
        <CheckRow
          label={t("scheduled.card.elevated")}
          hint={
            state.elevated.available
              ? t("scheduled.card.elevatedHint")
              : tx(state.elevated.reason) || t("scheduled.card.notAvailable")
          }
          checked={profile.tareaElevada}
          // Turning it off is always possible.
          disabled={busy || (!state.elevated.available && !profile.tareaElevada)}
          onChange={onElevated}
        />
        {elevatedTask && (
          <p className="m-0 pl-6.5 text-[11.5px] text-fg-secondary">
            {elevatedTask.registered
              ? t("scheduled.card.next", { date: formatDateTime(elevatedTask.nextRun) })
              : t("scheduled.card.elevatedNotRegistered")}
          </p>
        )}
      </div>

      <div className="flex items-center flex-wrap gap-1.5">
        <Button size="sm" variant="ghost" disabled={busy} onClick={onPreview}>
          <Eye size={12} aria-hidden="true" />
          {t("scheduled.card.preview")}
        </Button>
        <Button size="sm" variant="ghost" disabled={busy} onClick={onEdit}>
          <Pencil size={12} aria-hidden="true" />
          {t("scheduled.card.edit")}
        </Button>
        <Button
          size="sm"
          variant="ghost"
          disabled={busy || confirmDelete}
          onClick={() => setConfirmDelete(true)}
        >
          <Trash2 size={12} aria-hidden="true" />
          {t("scheduled.card.delete")}
        </Button>
      </div>
      {confirmDelete && (
        <AlertBanner
          tone="warning"
          action={
            <div className="flex gap-1.5">
              <Button size="sm" onClick={() => setConfirmDelete(false)}>
                {t("common.cancel")}
              </Button>
              <Button size="sm" variant="danger" disabled={busy} onClick={onDelete}>
                {t("scheduled.card.deleteConfirm")}
              </Button>
            </div>
          }
        >
          {t("scheduled.card.deleteBody")}
        </AlertBanner>
      )}
    </article>
  );
}

function nextRun(
  profile: CleanProfile,
  task: ScheduledTaskStatus | undefined,
  t: TFunction,
): string {
  if (profile.pausado) return t("scheduled.card.onPause");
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
