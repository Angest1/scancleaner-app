import type { DriveInfo } from "../../lib/ipc";
import type { CleanNotifyPolicy, CleanProfile, CleanSchedule } from "../../lib/ipcScheduledTypes";
import { WEEK_DAYS, formatTime } from "../../lib/scheduledFormat";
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
  const s = profile.programacion;
  const set = (next: CleanSchedule) => onChange({ ...profile, programacion: next });
  return (
    <FieldGroup title="Programación">
      <div className="flex items-center flex-wrap gap-3">
        <select
          aria-label="Frecuencia"
          className={INPUT_CLASS}
          value={s.tipo}
          onChange={(e) => set(scheduleOf(e.target.value as CleanSchedule["tipo"], s))}
        >
          <option value="diaria">Diaria</option>
          <option value="semanal">Semanal</option>
          <option value="mensual">Mensual</option>
          <option value="inicio_sesion">Al iniciar sesión</option>
          <option value="inactividad">Por inactividad</option>
        </select>
        {s.tipo === "mensual" && (
          <NumberField
            label="Día"
            value={s.dia}
            min={1}
            max={28}
            onChange={(dia) => set({ ...s, dia: dia ?? 1 })}
          />
        )}
        {"hora" in s && (
          <input
            type="time"
            aria-label="Hora"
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
            label="Retraso"
            value={s.retrasoMin}
            min={0}
            max={1440}
            unit="min"
            onChange={(n) => set({ ...s, retrasoMin: n ?? 0 })}
          />
        )}
      </div>
      {s.tipo === "semanal" && (
        <div className="flex flex-wrap gap-1.5">
          {WEEK_DAYS.map((d) => {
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
      <p className="m-0 text-[11.5px] text-fg-secondary">
        Si el equipo estaba apagado, se ejecuta en cuanto se pueda. Nunca despierta el equipo.
      </p>
    </FieldGroup>
  );
}

export function ConditionFields({ profile, onChange }: FieldsProps) {
  const c = profile.condiciones;
  const set = (patch: Partial<typeof c>) =>
    onChange({ ...profile, condiciones: { ...c, ...patch } });
  return (
    <FieldGroup title="Condiciones">
      <CheckRow
        label="Solo con el equipo enchufado"
        checked={c.soloConCorriente}
        onChange={(v) => set({ soloConCorriente: v })}
      />
      <CheckRow
        label="Detener si pasa a batería"
        checked={c.detenerEnBateria}
        onChange={(v) => set({ detenerEnBateria: v })}
      />
      <div className="flex items-center justify-between flex-wrap gap-2">
        <CheckRow
          label="Solo con el equipo inactivo"
          checked={c.soloInactivo}
          onChange={(v) => set({ soloInactivo: v })}
        />
        <NumberField
          label="Durante"
          value={c.inactivoMin}
          min={1}
          max={999}
          unit="min"
          disabled={!c.soloInactivo}
          onChange={(n) => set({ inactivoMin: n ?? 10 })}
        />
      </div>
      <CheckRow
        label="Detener al volver a usar el equipo"
        checked={c.detenerFinInactividad}
        disabled={!c.soloInactivo}
        onChange={(v) => set({ detenerFinInactividad: v })}
      />
      <div className="flex items-center flex-wrap gap-4">
        <NumberField
          label="Límite de duración"
          value={c.limiteMin}
          min={5}
          max={1440}
          unit="min"
          onChange={(n) => set({ limiteMin: n ?? 60 })}
        />
        <NumberField
          label="Solo si queda libre menos de"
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
          label="Reintentos si hay un juego"
          value={c.reintentosMax ?? 4}
          min={0}
          max={4}
          onChange={(n) => set({ reintentosMax: n ?? 4 })}
        />
        <NumberField
          label="Cada"
          value={c.reintentoMin ?? 30}
          min={5}
          max={240}
          unit="min"
          disabled={c.reintentosMax === 0}
          onChange={(n) => set({ reintentoMin: n ?? 30 })}
        />
      </div>
      <p className="m-0 text-[11.5px] text-fg-secondary">
        Con un juego o una app en pantalla completa, la limpieza se pospone. Las reglas de la tarea
        elevada esperan a su siguiente fecha.
      </p>
    </FieldGroup>
  );
}

export function DriveAndNotifyFields({
  profile,
  drives,
  onChange,
}: FieldsProps & { drives: DriveInfo[] }) {
  const fixed = drives.filter((d) => d.kind === "fixed").map((d) => d.rootPath);
  const all = profile.unidades.length === 0;
  const n = profile.notificacion;
  const setNotify = (next: CleanNotifyPolicy) => onChange({ ...profile, notificacion: next });
  return (
    <>
      <FieldGroup title="Unidades">
        <CheckRow
          label="Todas las unidades fijas"
          checked={all}
          disabled={fixed.length === 0}
          onChange={(v) => onChange({ ...profile, unidades: v ? [] : fixed })}
        />
        {!all && (
          <div className="flex flex-wrap gap-4 pl-6.5">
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
      <FieldGroup title="Notificación">
        <div className="flex items-center flex-wrap gap-3">
          <select
            aria-label="Cuándo notificar"
            className={INPUT_CLASS}
            value={n.tipo}
            onChange={(e) => {
              const tipo = e.target.value as CleanNotifyPolicy["tipo"];
              setNotify(tipo === "si_libera_mas" ? { tipo, mb: 500 } : { tipo });
            }}
          >
            <option value="siempre">Siempre</option>
            <option value="si_libera_mas">Solo si libera más de…</option>
            <option value="nunca">Nunca</option>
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
        <p className="m-0 text-[11.5px] text-fg-secondary">
          Los errores y las ejecuciones parciales siempre se notifican. Durante un juego, solo los
          errores.
        </p>
      </FieldGroup>
    </>
  );
}
