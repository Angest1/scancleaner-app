// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../../lib/ipc";
import type {
  CleanProfile,
  ScheduledCatalogRule,
  ScheduledState,
} from "../../lib/ipcScheduledTypes";
import { ScheduledCleanSection } from "./ScheduledCleanSection";

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));
vi.mock("../../lib/ipc", () => ({
  api: {
    scheduledState: vi.fn(),
    scheduledCatalog: vi.fn(),
    scheduledDefaultProfile: vi.fn(),
    scheduledPreview: vi.fn(),
    scheduledEnable: vi.fn().mockResolvedValue(undefined),
    scheduledDisable: vi.fn().mockResolvedValue(undefined),
    scheduledSaveProfile: vi.fn().mockResolvedValue(undefined),
    scheduledSetPromotion: vi.fn().mockResolvedValue(undefined),
    scheduledSetPaused: vi.fn().mockResolvedValue(undefined),
  },
}));

const profile: CleanProfile = {
  id: "mantenimiento-semanal",
  nombre: "Mantenimiento semanal",
  activo: true,
  pausado: false,
  tareaElevada: false,
  programacion: { tipo: "semanal", dias: [0], hora: 13, minuto: 0 },
  condiciones: {
    soloConCorriente: true,
    detenerEnBateria: true,
    soloInactivo: true,
    inactivoMin: 10,
    detenerFinInactividad: true,
    limiteMin: 60,
    espacioLibreMenorPct: null,
  },
  reglas: [
    { ruleId: "sys-user-temp", antiguedadMinHoras: 24, umbralMb: null, promovidaEn: null },
    { ruleId: "proj-node-modules", antiguedadMinHoras: 2160, umbralMb: null, promovidaEn: null },
  ],
  notificacion: { tipo: "siempre" },
  unidades: [],
};

const rule = (id: string, nombre: string, nivel: "seguro" | "revisar"): ScheduledCatalogRule => ({
  id,
  nombre,
  categoria: "Node",
  nivel,
  requiresAdmin: false,
  supportsAge: true,
  minAgeHours: 24,
  defaultAgeHours: 24,
  scheduledOnly: false,
  comoRegenerar: "npm install",
});

function state(patch: Partial<ScheduledState>): ScheduledState {
  return {
    enabled: false,
    profiles: [],
    tasks: [],
    tasksError: null,
    elevated: { available: false, reason: "La app está en una carpeta escribible." },
    appIsElevated: false,
    lastRuns: [],
    warnings: [],
    ...patch,
  };
}

const active = state({
  enabled: true,
  profiles: [profile],
  tasks: [
    {
      profileId: profile.id,
      elevated: false,
      registered: true,
      enabled: true,
      nextRun: "2026-03-08T13:00:00",
      lastRun: null,
      lastResult: null,
    },
  ],
});

describe("ScheduledCleanSection", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(api.scheduledState).mockResolvedValue(state({}));
    vi.mocked(api.scheduledDefaultProfile).mockResolvedValue(profile);
    vi.mocked(api.scheduledCatalog).mockResolvedValue([
      rule("sys-user-temp", "Temporales", "seguro"),
      rule("proj-node-modules", "node_modules", "revisar"),
    ]);
    vi.mocked(api.scheduledPreview).mockResolvedValue({
      rules: [
        {
          ruleId: "sys-user-temp",
          nombre: "Temporales",
          categoria: "Sistema",
          nivel: "seguro",
          items: 3,
          bytes: 2048,
          upperBound: false,
          skipped: null,
        },
      ],
      estimatedBytes: 2048,
      reviewBytes: 0,
      nextRun: "2026-03-08T13:00:00",
    });
  });
  afterEach(cleanup);

  it("starts off and registers nothing until the preview is confirmed", async () => {
    render(<ScheduledCleanSection drives={[]} />);
    const toggle = await screen.findByRole("switch", { name: "Limpieza programada" });
    await waitFor(() => expect((toggle as HTMLInputElement).disabled).toBe(false));
    expect((toggle as HTMLInputElement).checked).toBe(false);

    fireEvent.click(toggle);
    const dialog = await screen.findByRole("dialog");
    await within(dialog).findByText("Temporales");
    expect(api.scheduledPreview).toHaveBeenCalledWith(profile);
    expect(api.scheduledEnable).not.toHaveBeenCalled();

    fireEvent.click(within(dialog).getByText("Activar y registrar la tarea"));
    await waitFor(() => expect(api.scheduledEnable).toHaveBeenCalledWith(profile));
  });

  it("disables the elevated option and says why", async () => {
    vi.mocked(api.scheduledState).mockResolvedValue(active);
    render(<ScheduledCleanSection drives={[]} />);
    const option = await screen.findByLabelText(/Tarea elevada/);
    expect((option as HTMLInputElement).disabled).toBe(true);
    expect(screen.getByText(/La app está en una carpeta escribible/)).toBeTruthy();
  });

  it("promotes one review rule only after the explicit confirmation", async () => {
    vi.mocked(api.scheduledState).mockResolvedValue(active);
    render(<ScheduledCleanSection drives={[]} />);
    fireEvent.click(await screen.findByText("Editar"));
    const buttons = await screen.findAllByText("Automatizar…");
    expect(buttons).toHaveLength(1);
    fireEvent.click(buttons[0]);

    const confirm = screen.getByText("Automatizar esta regla").closest("button");
    expect(confirm?.disabled).toBe(true);
    expect(api.scheduledSetPromotion).not.toHaveBeenCalled();
    fireEvent.click(screen.getByLabelText(/Entiendo el riesgo/));
    fireEvent.click(screen.getByText("Automatizar esta regla"));
    await waitFor(() =>
      expect(api.scheduledSetPromotion).toHaveBeenCalledWith(
        profile.id,
        "proj-node-modules",
        true,
        true,
      ),
    );
  });

  it("pauses without deleting and asks before deleting", async () => {
    vi.mocked(api.scheduledState).mockResolvedValue(active);
    render(<ScheduledCleanSection drives={[]} />);
    fireEvent.click(await screen.findByText("Pausar"));
    await waitFor(() => expect(api.scheduledSetPaused).toHaveBeenCalledWith(profile.id, true));
    fireEvent.click(screen.getByText("Eliminar perfil"));
    expect(screen.getByText(/Se eliminarán el perfil y sus tareas/)).toBeTruthy();
  });
});
