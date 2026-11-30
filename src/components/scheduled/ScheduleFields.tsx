import { useTranslation } from "react-i18next";
import type { DriveInfo } from "../../lib/ipc";
import type { CleanNotifyPolicy, CleanProfile, CleanSchedule } from "../../lib/ipcScheduledTypes";
import { formatTime, weekDays } from "../../lib/scheduledFormat";
import { CheckRow, FieldGroup, INPUT_CLASS, NumberField } from "../ui/FormFields";

interface FieldsProps {
  profile: CleanProfile;
  onChange: (next: CleanProfile) => void;
}

const DEFAULT_TIME = { hora: 13, minuto: 0 };

function scheduleOf(tipo: CleanSchedule["tipo"], previous: CleanSchedule): CleanSchedule {
  const time = "hora" in previous ? { hora: previous.hora, minuto: previous.minuto } : DEFAULT_TIME;
  switch (tipo) {
    case "diaria":
      return { tipo, ...time };
    case "semanal":
      return { tipo, dias: [0], ...time };
    case "mensual":
      return { tipo, dia: 1, ...time };
    case "inicio_sesion":
      return { tipo, retrasoMin: 10 };
    case "inactividad":
      return { tipo };
  }
}

export function ScheduleFields({ profile, onChange }: FieldsProps) {
  const { t } = useTranslation();
  const s = profile.programacion;
  const set = (next: CleanSchedule) => onChange({ ...profile, programacion: next });
  return (
    <FieldGroup title={t("scheduled.fields.schedule")}>
      <div className="flex items-center flex-wrap gap-3">
        <select
          aria-label={t("scheduled.fields.frequency")}
          className={INPUT_CLASS}
          value={s.tipo}
          onChange={(e) => set(scheduleOf(e.target.value as CleanSchedule["tipo"], s))}
        >
          <option value="diaria">{t("scheduled.fields.daily")}</option>
          <option value="semanal">{t("scheduled.fields.weekly")}</option>
          <option value="mensual">{t("scheduled.fields.monthly")}</option>
          <option value="inicio_sesion">{t("scheduled.fields.atLogon")}</option>
          <option value="inactividad">{t("scheduled.fields.idle")}</option>
        </select>
        {s.tipo === "mensual" && (
          <NumberField
            label={t("scheduled.fields.day")}
            value={s.dia}
            min={1}
            max={28}
            onChange={(dia) => set({ ...s, dia: dia ?? 1 })}
          />
        )}
        {"hora" in s && (
          <input
            type="time"
            aria-label={t("scheduled.fields.time")}
            className={`${INPUT_CLASS} mono`}
            value={formatTime(s.hora, s.minuto)}
            onChange={(e) => {
              const [hora, minuto] = e.target.value.split(":").map(Number);
              if (Number.isInteger(hora) && Number.isInteger(minuto)) set({ ...s, hora, minuto });
            }}
          />
        )}
        {s.tipo === "inicio_sesion" && (
          <NumberField
            label={t("scheduled.fields.delay")}
            value={s.retrasoMin}
            min={0}
            max={1440}
            unit="min"
            onChange={(n) => set({ ...s, retrasoMin: n ?? 0 })}
          />
        )}
      </div>
      {s.tipo === "semanal" && (
        <div className="sc-appear flex flex-wrap gap-1.5">
          {weekDays().map((d) => {
            const on = s.dias.includes(d.value);
            return (
              <button
                key={d.value}
                type="button"
                aria-pressed={on}
                aria-label={d.name}
                onClick={() =>
                  set({
                    ...s,
                    dias: on ? s.dias.filter((v) => v !== d.value) : [...s.dias, d.value],
                  })
                }
                className={`h-8 px-2.5 rounded-[8px] border text-[12px] font-medium cursor-pointer transition-[background-color,color,border-color,transform] duration-140 active:scale-[0.97] ${
                  on
                    ? "bg-accent-soft text-accent border-accent-border"
                    : "bg-transparent text-fg-secondary border-border-default hover:text-fg-primary"
                }`}
              >
                {d.label}
              </button>
            );
          })}
        </div>
      )}
      <p className="m-0 text-[11.5px] text-fg-secondary">{t("scheduled.fields.scheduleHint")}</p>
    </FieldGroup>
  );
}

export function ConditionFields({ profile, onChange }: FieldsProps) {
  const { t } = useTranslation();
  const c = profile.condiciones;
  const set = (patch: Partial<typeof c>) =>
    onChange({ ...profile, condiciones: { ...c, ...patch } });
  return (
    <FieldGroup title={t("scheduled.fields.conditions")}>
      <CheckRow
        label={t("scheduled.fields.onlyPlugged")}
        checked={c.soloConCorriente}
        onChange={(v) => set({ soloConCorriente: v })}
      />
      <CheckRow
        label={t("scheduled.fields.stopOnBattery")}
        checked={c.detenerEnBateria}
        onChange={(v) => set({ detenerEnBateria: v })}
      />
      <div className="flex items-center justify-between flex-wrap gap-2">
        <CheckRow
          label={t("scheduled.fields.onlyIdle")}
          checked={c.soloInactivo}
          onChange={(v) => set({ soloInactivo: v })}
        />
        <NumberField
          label={t("scheduled.fields.idleFor")}
          value={c.inactivoMin}
          min={1}
          max={999}
          unit="min"
          disabled={!c.soloInactivo}
          onChange={(n) => set({ inactivoMin: n ?? 10 })}
        />
      </div>
      <CheckRow
        label={t("scheduled.fields.stopOnUse")}
        checked={c.detenerFinInactividad}
        disabled={!c.soloInactivo}
        onChange={(v) => set({ detenerFinInactividad: v })}
      />
      <div className="flex items-center flex-wrap gap-4">
        <NumberField
          label={t("scheduled.fields.timeLimit")}
          value={c.limiteMin}
          min={5}
          max={1440}
          unit="min"
          onChange={(n) => set({ limiteMin: n ?? 60 })}
        />
        <NumberField
          label={t("scheduled.fields.freeBelow")}
          value={c.espacioLibreMenorPct}
          min={1}
          max={99}
          unit="%"
          placeholder="—"
          onChange={(n) => set({ espacioLibreMenorPct: n })}
        />
      </div>
      <div className="flex items-center flex-wrap gap-4">
        <NumberField
          label={t("scheduled.fields.retries")}
          value={c.reintentosMax ?? 4}
          min={0}
          max={4}
          onChange={(n) => set({ reintentosMax: n ?? 4 })}
        />
        <NumberField
          label={t("scheduled.fields.every")}
          value={c.reintentoMin ?? 30}
          min={5}
          max={240}
          unit="min"
          disabled={c.reintentosMax === 0}
          onChange={(n) => set({ reintentoMin: n ?? 30 })}
        />
      </div>
      <p className="m-0 text-[11.5px] text-fg-secondary">{t("scheduled.fields.gameHint")}</p>
    </FieldGroup>
  );
}

export function DriveAndNotifyFields({
  profile,
  drives,
  onChange,
}: FieldsProps & { drives: DriveInfo[] }) {
  const { t } = useTranslation();
  const fixed = drives.filter((d) => d.kind === "fixed").map((d) => d.rootPath);
  const all = profile.unidades.length === 0;
  const n = profile.notificacion;
  const setNotify = (next: CleanNotifyPolicy) => onChange({ ...profile, notificacion: next });
  return (
    <>
      <FieldGroup title={t("scheduled.fields.drives")}>
        <CheckRow
          label={t("scheduled.fields.allDrives")}
          checked={all}
          disabled={fixed.length === 0}
          onChange={(v) => onChange({ ...profile, unidades: v ? [] : fixed })}
        />
        {!all && (
          <div className="sc-appear flex flex-wrap gap-4 pl-6.5">
            {fixed.map((root) => {
              const on = profile.unidades.includes(root);
              return (
                <CheckRow
                  key={root}
                  label={<span className="mono">{root}</span>}
                  checked={on}
                  // An empty list means "all": the last one stays.
                  disabled={on && profile.unidades.length === 1}
                  onChange={() =>
                    onChange({
                      ...profile,
                      unidades: on
                        ? profile.unidades.filter((u) => u !== root)
                        : [...profile.unidades, root],
                    })
                  }
                />
              );
            })}
          </div>
        )}
      </FieldGroup>
      <FieldGroup title={t("scheduled.fields.notification")}>
        <div className="flex items-center flex-wrap gap-3">
          <select
            aria-label={t("scheduled.fields.whenNotify")}
            className={INPUT_CLASS}
            value={n.tipo}
            onChange={(e) => {
              const tipo = e.target.value as CleanNotifyPolicy["tipo"];
              setNotify(tipo === "si_libera_mas" ? { tipo, mb: 500 } : { tipo });
            }}
          >
            <option value="siempre">{t("scheduled.fields.always")}</option>
            <option value="si_libera_mas">{t("scheduled.fields.onlyIfFrees")}</option>
            <option value="nunca">{t("scheduled.fields.never")}</option>
          </select>
          {n.tipo === "si_libera_mas" && (
            <NumberField
              label=""
              value={n.mb}
              min={1}
              max={1_000_000}
              unit="MB"
              onChange={(mb) => setNotify({ tipo: "si_libera_mas", mb: mb ?? 1 })}
            />
          )}
        </div>
        <p className="m-0 text-[11.5px] text-fg-secondary">{t("scheduled.fields.notifyHint")}</p>
      </FieldGroup>
    </>
  );
}
