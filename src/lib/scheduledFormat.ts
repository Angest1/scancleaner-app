import type { BadgeTone } from "../components/ui/Badge";
import type { CleanProfile, CleanSchedule, CleanupRunOutcome } from "./ipcScheduledTypes";

export const WEEK_DAYS = [
  { value: 1, label: "Lun", name: "lunes" },
  { value: 2, label: "Mar", name: "martes" },
  { value: 3, label: "Mié", name: "miércoles" },
  { value: 4, label: "Jue", name: "jueves" },
  { value: 5, label: "Vie", name: "viernes" },
  { value: 6, label: "Sáb", name: "sábado" },
  { value: 0, label: "Dom", name: "domingo" },
];

export function formatTime(hora: number, minuto: number): string {
  return `${String(hora).padStart(2, "0")}:${String(minuto).padStart(2, "0")}`;
}

export function describeSchedule(s: CleanSchedule): string {
  switch (s.tipo) {
    case "diaria":
      return `Cada día a las ${formatTime(s.hora, s.minuto)}`;
    case "semanal": {
      const days = WEEK_DAYS.filter((d) => s.dias.includes(d.value)).map((d) => d.name);
      return `Cada ${days.join(", ")} a las ${formatTime(s.hora, s.minuto)}`;
    }
    case "mensual":
      return `El día ${s.dia} de cada mes a las ${formatTime(s.hora, s.minuto)}`;
    case "inicio_sesion":
      return s.retrasoMin > 0
        ? `${s.retrasoMin} min después de iniciar sesión`
        : "Al iniciar sesión";
    case "inactividad":
      return "Cuando el equipo está inactivo";
  }
}

export function describeConditions(p: CleanProfile): string[] {
  const c = p.condiciones;
  const out: string[] = [];
  if (c.soloConCorriente) out.push("Solo con corriente");
  if (c.soloInactivo) out.push(`Inactivo ${c.inactivoMin} min`);
  out.push(`Límite ${c.limiteMin} min`);
  if (c.espacioLibreMenorPct !== null) out.push(`Libre < ${c.espacioLibreMenorPct} %`);
  if (p.unidades.length > 0) out.push(p.unidades.join(", "));
  return out;
}

export function formatDateTime(iso: string | null): string {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "—";
  return d.toLocaleString("es-ES", {
    weekday: "short",
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export const OUTCOME: Record<CleanupRunOutcome, { label: string; tone: BadgeTone }> = {
  exito: { label: "Correcta", tone: "success" },
  parcial: { label: "Parcial", tone: "warning" },
  error: { label: "Con error", tone: "danger" },
  omitida: { label: "Omitida", tone: "neutral" },
  pospuesta: { label: "Pospuesta", tone: "neutral" },
  interrumpida: { label: "Interrumpida", tone: "danger" },
};

/** New profile with the same rules as the base one and nothing promoted. */
export function newProfileFrom(base: CleanProfile): CleanProfile {
  return {
    ...base,
    id: `perfil-${crypto.randomUUID().slice(0, 8)}`,
    nombre: "Nuevo perfil",
    pausado: false,
    tareaElevada: false,
    reglas: base.reglas.map((r) => ({ ...r, promovidaEn: null })),
  };
}
