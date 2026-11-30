import type { BadgeTone } from "../components/ui/Badge";
import i18n, { t } from "./i18n";
import type { CleanProfile, CleanSchedule, CleanupRunOutcome } from "./ipcScheduledTypes";

/** From Monday to Sunday, in the active language. */
export function weekDays() {
  const text = (value: number, weekday: "short" | "long") =>
    // 4 January 1970 was a Sunday.
    new Intl.DateTimeFormat(i18n.language, { weekday, timeZone: "UTC" }).format(
      Date.UTC(1970, 0, 4 + value),
    );
  return [1, 2, 3, 4, 5, 6, 0].map((value) => {
    const short = text(value, "short");
    return {
      value,
      label: short.charAt(0).toUpperCase() + short.slice(1),
      name: text(value, "long"),
    };
  });
}

export function formatTime(hora: number, minuto: number): string {
  return `${String(hora).padStart(2, "0")}:${String(minuto).padStart(2, "0")}`;
}

export function describeSchedule(s: CleanSchedule): string {
  switch (s.tipo) {
    case "diaria":
      return t("scheduled.format.daily", { time: formatTime(s.hora, s.minuto) });
    case "semanal": {
      const names = weekDays()
        .filter((d) => s.dias.includes(d.value))
        .map((d) => d.name);
      const days = new Intl.ListFormat(i18n.language).format(names);
      return t("scheduled.format.weekly", {
        days,
        time: formatTime(s.hora, s.minuto),
      });
    }
    case "mensual":
      return t("scheduled.format.monthly", { day: s.dia, time: formatTime(s.hora, s.minuto) });
    case "inicio_sesion":
      return s.retrasoMin > 0
        ? t("scheduled.format.afterLogon", { min: s.retrasoMin })
        : t("scheduled.format.atLogon");
    case "inactividad":
      return t("scheduled.format.idle");
  }
}

export function describeConditions(p: CleanProfile): string[] {
  const c = p.condiciones;
  const out: string[] = [];
  if (c.soloConCorriente) out.push(t("scheduled.format.onlyPlugged"));
  if (c.soloInactivo) out.push(t("scheduled.format.idleFor", { min: c.inactivoMin }));
  out.push(t("scheduled.format.limit", { min: c.limiteMin }));
  if (c.espacioLibreMenorPct !== null)
    out.push(t("scheduled.format.freeBelow", { percent: c.espacioLibreMenorPct }));
  if (p.unidades.length > 0) out.push(p.unidades.join(", "));
  return out;
}

export function formatDateTime(iso: string | null): string {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "—";
  return d.toLocaleString(i18n.language, {
    weekday: "short",
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export const OUTCOME: Record<CleanupRunOutcome, { label: string; tone: BadgeTone }> = {
  exito: { label: "scheduled.outcome.success", tone: "success" },
  parcial: { label: "scheduled.outcome.partial", tone: "warning" },
  error: { label: "scheduled.outcome.error", tone: "danger" },
  omitida: { label: "scheduled.outcome.skipped", tone: "neutral" },
  pospuesta: { label: "scheduled.outcome.postponed", tone: "neutral" },
  interrumpida: { label: "scheduled.outcome.interrupted", tone: "danger" },
};

/** New profile with the same rules as the base one and nothing promoted. */
export function newProfileFrom(base: CleanProfile): CleanProfile {
  return {
    ...base,
    id: `perfil-${crypto.randomUUID().slice(0, 8)}`,
    nombre: t("scheduled.section.newProfile"),
    pausado: false,
    tareaElevada: false,
    reglas: base.reglas.map((r) => ({ ...r, promovidaEn: null })),
  };
}
