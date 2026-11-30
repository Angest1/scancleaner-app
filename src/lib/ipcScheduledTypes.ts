import type { DevSafetyLevel } from "./ipcDevTypes";

/** Days follow the Task Scheduler: 0 = Sunday … 6 = Saturday. */
export type CleanSchedule =
  | { tipo: "diaria"; hora: number; minuto: number }
  | { tipo: "semanal"; dias: number[]; hora: number; minuto: number }
  | { tipo: "mensual"; dia: number; hora: number; minuto: number }
  | { tipo: "inicio_sesion"; retrasoMin: number }
  | { tipo: "inactividad" };

export interface CleanConditions {
  soloConCorriente: boolean;
  detenerEnBateria: boolean;
  soloInactivo: boolean;
  inactivoMin: number;
  detenerFinInactividad: boolean;
  limiteMin: number;
  espacioLibreMenorPct: number | null;
  /** Wait before retrying a run postponed by a game. Not sent when it is 30. */
  reintentoMin?: number;
  /** 0 = never. Not sent when it is 4. */
  reintentosMax?: number;
}

export interface CleanProfileRule {
  ruleId: string;
  antiguedadMinHoras: number | null;
  umbralMb: number | null;
  promovidaEn: string | null;
}

export type CleanNotifyPolicy =
  | { tipo: "siempre" }
  | { tipo: "si_libera_mas"; mb: number }
  | { tipo: "nunca" };

export interface CleanProfile {
  id: string;
  nombre: string;
  activo: boolean;
  pausado: boolean;
  tareaElevada: boolean;
  programacion: CleanSchedule;
  condiciones: CleanConditions;
  reglas: CleanProfileRule[];
  notificacion: CleanNotifyPolicy;
  unidades: string[];
}

export interface ScheduledTaskStatus {
  profileId: string;
  elevated: boolean;
  registered: boolean;
  enabled: boolean;
  nextRun: string | null;
  lastRun: string | null;
  lastResult: number | null;
}

export type CleanupRunOutcome =
  | "exito"
  | "parcial"
  | "error"
  | "omitida"
  | "pospuesta"
  | "interrumpida";

export interface CleanupRun {
  runId: string;
  date: string;
  origen: "manual" | "programado";
  profileName: string | null;
  elevated: boolean;
  outcome: CleanupRunOutcome;
  reason: string | null;
  estimatedBytes: number;
  freedBytes: number;
  realFreedBytes: number | null;
  reviewBytes: number;
  items: number;
  errors: string[];
  categories: { categoria: string; bytes: number }[];
  skippedRules: { nombre: string; motivo: string }[];
}

export interface ScheduledState {
  enabled: boolean;
  profiles: CleanProfile[];
  tasks: ScheduledTaskStatus[];
  tasksError: string | null;
  elevated: { available: boolean; reason: string | null };
  appIsElevated: boolean;
  lastRuns: { profileId: string; run: CleanupRun }[];
  warnings: string[];
}

export interface ScheduledCatalogRule {
  id: string;
  nombre: string;
  categoria: string;
  nivel: DevSafetyLevel;
  requiresAdmin: boolean;
  supportsAge: boolean;
  minAgeHours: number;
  defaultAgeHours: number | null;
  scheduledOnly: boolean;
  comoRegenerar: string;
}

export interface ScheduledRulePreview {
  ruleId: string;
  nombre: string;
  categoria: string;
  nivel: DevSafetyLevel | null;
  items: number;
  bytes: number;
  upperBound: boolean;
  skipped: string | null;
}

export interface ScheduledPreview {
  rules: ScheduledRulePreview[];
  estimatedBytes: number;
  reviewBytes: number;
  nextRun: string | null;
}

export interface PreinstalledApp {
  fullName: string;
  familyName: string;
  name: string;
  publisher: string;
  version: string;
  sizeBytes: number | null;
  isSystem: boolean;
  installLocation: string | null;
  lockedReason: string | null;
}

export interface PreinstalledRemoval {
  fullName: string;
  familyName: string;
  name: string;
  installLocation: string | null;
  error: string | null;
}
