import type { DevCandidate } from "./ipcDevTypes";

export interface GamingSource {
  tipo: "oficial" | "contraste";
  titulo: string;
  url: string;
  soloIndice: boolean;
  nota: string | null;
}

export interface GamingVerification {
  fecha: string;
  builds: string[];
}

export interface GamingAction {
  indice: number;
  etiqueta: string;
}

export interface GamingAccess {
  id: string;
  titulo: string;
  queHace: string;
  pasos: string[];
  avisoShaders: boolean;
  accion: { etiqueta: string } | null;
  accionDisponible: boolean;
  sizeBytes: number | null;
  lastModifiedTs: number | null;
  fuentesDetalle: GamingSource[];
  verificado: GamingVerification;
}

export interface GamingPendingRule {
  id: string;
  nombre: string;
  motivo: string;
  fuentes: GamingSource[];
  verificado: GamingVerification | null;
}

export interface InstalledGame {
  appId: number;
  nombre: string;
  biblioteca: string;
  sizeBytes: number;
  ultimaPartida: number | null;
  diasSinJugar: number | null;
  sugerido: boolean;
}

export interface GamingCleaningReport {
  juego: { enJuego: boolean };
  avisoShaders: string;
  accesos: GamingAccess[];
  candidatos: DevCandidate[];
  pendientes: GamingPendingRule[];
  steamDetectado: boolean;
  juegos: InstalledGame[];
  diasSinJugar: number;
}

export type GamingStateValue = "activado" | "desactivado" | "no-disponible" | "desconocido";

export interface GamingCard {
  id: string;
  grupo: "esenciales" | "hardware" | "avanzado";
  titulo: string;
  queHace: string;
  recomendacion: string;
  requisitos: string | null;
  riesgo: string | null;
  subitems: { titulo: string; detalle: string; destacarSiHibrida: boolean }[];
  confirmar: string | null;
  estado: { valor: GamingStateValue; detalle: string };
  avisos: { nivel: "info" | "aviso" | "peligro"; texto: string }[];
  accionesActivas: GamingAction[];
  fuentesDetalle: GamingSource[];
  verificado: GamingVerification;
  verificadoAqui: boolean;
}

export interface GamingSettingsReport {
  windowsBuild: number | null;
  tarjetas: GamingCard[];
}

export type GamingStepStatus = "pendiente" | "pendiente-reinicio" | "hecho" | "detectado";

export interface GamingStep {
  id: string;
  titulo: string;
  explicacion: string;
  ajuste: string | null;
  reinicio: boolean;
  opcional: boolean;
  estado: GamingStepStatus;
  acciones: GamingAction[];
  fuentesDetalle: GamingSource[];
  verificado: GamingVerification;
}

export interface GamingChecklist {
  pasos: GamingStep[];
  hechos: number;
  total: number;
}

export interface GamingLimits {
  noHace: string[];
  mitos: {
    afirmacion: string;
    realidad: string;
    fuentesDetalle: GamingSource[];
    verificado: GamingVerification;
  }[];
}
