// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../lib/ipc";
import type { DevCandidate } from "../lib/ipcDevTypes";
import type { GamingCard, GamingCleaningReport, GamingStep } from "../lib/ipcGamingTypes";
import { GamingView } from "./GamingView";

const focus: { fire: (() => void) | null } = { fire: null };
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (_name: string, handler: () => void) => {
    focus.fire = handler;
    return () => {};
  }),
}));
vi.mock("../lib/ipc", () => ({
  api: {
    gamingCleaning: vi.fn(),
    gamingPreview: vi.fn(),
    gamingExecute: vi.fn(),
    gamingSettings: vi.fn(),
    gamingLimits: vi.fn(),
    gamingChecklist: vi.fn(),
    gamingMark: vi.fn(),
    gamingReset: vi.fn(),
    gamingExport: vi.fn(),
    gamingSetUnplayedDays: vi.fn(),
    gamingOpen: vi.fn(),
    gamingOpenSource: vi.fn(),
  },
}));

const SHADERS = "Borrar estos cachés obliga a recompilar los shaders";
const source = {
  tipo: "oficial" as const,
  titulo: "Doc oficial",
  url: "https://learn.microsoft.com/x",
  soloIndice: false,
  nota: null,
};
const verificado = { fecha: "2026-11-30", builds: ["19045.6466"] };

const candidate: DevCandidate = {
  id: "c1",
  ruleId: "gaming-nvidia-shader-cache",
  nombre: "Caché de shaders",
  categoria: "Gaming",
  tipo: "cache-global",
  nivel: "revisar",
  path: "C:cache",
  extraPaths: [],
  deleteDirContentsOnly: true,
  projectName: null,
  projectRoot: null,
  projectAgeDays: null,
  noGitRepo: false,
  sizeBytes: 2048,
  itemCount: 3,
  lastModifiedTs: 1_760_000_000,
  method: "papelera",
  command: null,
  preCommands: [],
  allowRecycleBinOption: true,
  requiresAdmin: false,
  blockingProcessesRunning: [],
  blockingProcessesSpec: ["juego en curso"],
  warning: null,
  blockedReason: null,
  comoRegenerar: "Se regenera",
  preselected: true,
};

const cleaning = (over: Partial<GamingCleaningReport> = {}): GamingCleaningReport => ({
  juego: { enJuego: false },
  avisoShaders: SHADERS,
  accesos: [
    {
      id: "directx-shader-cache",
      titulo: "Caché de shaders de DirectX",
      queHace: "Usa el Liberador de espacio.",
      pasos: ["Marca la casilla."],
      avisoShaders: true,
      accion: { etiqueta: "Abrir Liberador de espacio" },
      accionDisponible: true,
      sizeBytes: 4096,
      lastModifiedTs: 1_760_000_000,
      fuentesDetalle: [source],
      verificado,
    },
    {
      id: "juegos-sin-jugar",
      titulo: "Juegos sin jugar",
      queHace: "Solo los muestra.",
      pasos: ["Desinstala desde Steam."],
      avisoShaders: false,
      accion: { etiqueta: "Abrir Aplicaciones instaladas" },
      accionDisponible: true,
      sizeBytes: null,
      lastModifiedTs: 1_760_000_000,
      fuentesDetalle: [source],
      verificado,
    },
  ],
  candidatos: [],
  pendientes: [],
  steamDetectado: true,
  juegos: [
    {
      appId: 1,
      nombre: "Juego viejo",
      biblioteca: "D:\\Steam",
      sizeBytes: 1024,
      ultimaPartida: 1_700_000_000,
      diasSinJugar: 400,
      sugerido: true,
    },
  ],
  diasSinJugar: 90,
  ...over,
});

const card = (over: Partial<GamingCard>): GamingCard => ({
  id: "modo-juego",
  grupo: "esenciales",
  titulo: "Modo de juego",
  queHace: "Prioriza el juego.",
  recomendacion: "recomendado",
  requisitos: null,
  riesgo: null,
  subitems: [],
  confirmar: null,
  estado: { valor: "desconocido", detalle: "Revisa en Configuración" },
  avisos: [],
  accionesActivas: [{ indice: 0, etiqueta: "Abrir en Configuración" }],
  fuentesDetalle: [source],
  verificado,
  verificadoAqui: true,
  ...over,
});

const vmp = card({
  id: "vmp",
  grupo: "avanzado",
  titulo: "Plataforma de máquina virtual",
  recomendacion: "avanzado con riesgo",
  confirmar: "Reduce la seguridad del equipo.",
  avisos: [{ nivel: "peligro", texto: "Desactivarla romperá: WSL2, Docker Desktop." }],
  accionesActivas: [{ indice: 0, etiqueta: "Abrir Características" }],
});

const step = (over: Partial<GamingStep>): GamingStep => ({
  id: "drivers",
  titulo: "Driver de la GPU",
  explicacion: "Instala el oficial.",
  ajuste: "driver-gpu",
  reinicio: true,
  opcional: false,
  estado: "pendiente",
  acciones: [],
  fuentesDetalle: [source],
  verificado,
  ...over,
});

const list = (...pasos: GamingStep[]) => ({ pasos, hechos: 0, total: pasos.length });

const show = (tab: "Ajustes" | "Instalación fresca") => {
  render(<GamingView onToast={() => {}} />);
  fireEvent.click(screen.getByText(tab));
};

beforeEach(() => {
  vi.clearAllMocks();
  focus.fire = null;
  vi.mocked(api.gamingCleaning).mockResolvedValue(cleaning());
  vi.mocked(api.gamingSettings).mockResolvedValue({ windowsBuild: 19045, tarjetas: [card({})] });
  vi.mocked(api.gamingChecklist).mockResolvedValue(list(step({})));
  vi.mocked(api.gamingLimits).mockResolvedValue({ noHace: [], mitos: [] });
  vi.mocked(api.gamingOpen).mockResolvedValue();
  vi.mocked(api.gamingOpenSource).mockResolvedValue();
});
afterEach(cleanup);

describe("Limpieza gaming", () => {
  it("selects nothing by itself, even if a candidate asks for it", async () => {
    vi.mocked(api.gamingCleaning).mockResolvedValue(cleaning({ candidatos: [candidate] }));
    render(<GamingView onToast={() => {}} />);
    await screen.findByText("Caché de shaders");
    const boxes = screen.getAllByRole("checkbox") as HTMLInputElement[];
    expect(boxes.length).toBe(1);
    expect(boxes[0].checked).toBe(false);
    expect(api.gamingPreview).not.toHaveBeenCalled();
  });

  it("shows the mandatory shader notice, the size and the native tool", async () => {
    render(<GamingView onToast={() => {}} />);
    await screen.findByText("Caché de shaders de DirectX");
    expect(screen.getByText(SHADERS)).toBeTruthy();
    expect(screen.getByText("4,00 KB")).toBeTruthy();
    fireEvent.click(screen.getByText("Abrir Liberador de espacio"));
    expect(api.gamingOpen).toHaveBeenCalledWith("directx-shader-cache", 0);
  });

  it("only previews what the user checked and runs the plan of the backend", async () => {
    vi.mocked(api.gamingCleaning).mockResolvedValue(cleaning({ candidatos: [candidate] }));
    vi.mocked(api.gamingPreview).mockResolvedValue({
      planId: "p1",
      totalItems: 1,
      totalSize: 2048,
      byCategory: {},
      byLevel: {},
      warnings: [],
      blockedItems: [],
      items: [
        {
          id: "c1",
          ruleId: candidate.ruleId,
          nombre: candidate.nombre,
          path: candidate.path,
          metodo: "papelera",
          command: null,
          nativeCommand: null,
          args: [],
          estimatedBytes: 2048,
        },
      ],
      createdAt: 0,
    } as never);
    vi.mocked(api.gamingExecute).mockResolvedValue({
      succeededCount: 1,
      skippedCount: 0,
      failedCount: 0,
    } as never);
    render(<GamingView onToast={() => {}} />);
    fireEvent.click(await screen.findByRole("checkbox"));
    fireEvent.click(screen.getByText("Revisar antes de borrar"));
    fireEvent.click(await screen.findByText("Enviar a la Papelera"));
    await waitFor(() => expect(api.gamingExecute).toHaveBeenCalledWith("p1"));
    expect(api.gamingPreview).toHaveBeenCalledWith(["c1"]);
  });

  it("lists unplayed games with no way to select or delete them", async () => {
    render(<GamingView onToast={() => {}} />);
    const row = (await screen.findByText("Juego viejo")).closest("li") as HTMLElement;
    expect(within(row).getByText("Sin jugar hace 400 días")).toBeTruthy();
    expect(within(row).queryByRole("button")).toBeNull();
    expect(within(row).queryByRole("checkbox")).toBeNull();
    expect(screen.getByText(/puedes perder partidas guardadas locales y mods/)).toBeTruthy();
  });

  it("saves the chosen days once, when the field is left", async () => {
    vi.mocked(api.gamingSetUnplayedDays).mockResolvedValue();
    render(<GamingView onToast={() => {}} />);
    const field = await screen.findByRole("spinbutton");
    fireEvent.change(field, { target: { value: "30" } });
    expect(api.gamingSetUnplayedDays).not.toHaveBeenCalled();
    fireEvent.blur(field);
    await waitFor(() => expect(api.gamingSetUnplayedDays).toHaveBeenCalledWith(30));
    expect(api.gamingSetUnplayedDays).toHaveBeenCalledTimes(1);
  });

  it("says when a game is running and hides accesses that were not tried here", async () => {
    const report = cleaning({ juego: { enJuego: true } });
    report.accesos[0].accionDisponible = false;
    vi.mocked(api.gamingCleaning).mockResolvedValue(report);
    render(<GamingView onToast={() => {}} />);
    await screen.findByText(/la limpieza gaming espera/);
    expect(screen.queryByText("Abrir Liberador de espacio")).toBeNull();
    expect(screen.getByText(/TODO: verificar/)).toBeTruthy();
  });
});

describe("Ajustes", () => {
  it("shows an unreadable state as something to check in Windows", async () => {
    show("Ajustes");
    expect(await screen.findByText("Revisa en Configuración")).toBeTruthy();
  });

  it("offers no access where it was not tried", async () => {
    vi.mocked(api.gamingSettings).mockResolvedValue({
      windowsBuild: 26200,
      tarjetas: [card({ accionesActivas: [], verificadoAqui: false })],
    });
    show("Ajustes");
    await screen.findByText(/TODO: verificar/);
    expect(screen.queryByText("Abrir en Configuración")).toBeNull();
  });

  it("keeps the risky group closed and asks before opening, listing what would break", async () => {
    vi.mocked(api.gamingSettings).mockResolvedValue({ windowsBuild: 19045, tarjetas: [vmp] });
    show("Ajustes");
    const group = await screen.findByRole("button", { name: "Avanzado (con riesgo)" });
    expect(group.getAttribute("aria-expanded")).toBe("false");
    const panel = document.getElementById(group.getAttribute("aria-controls") ?? "");
    expect(panel?.hasAttribute("inert")).toBe(true);

    fireEvent.click(group);
    expect(panel?.hasAttribute("inert")).toBe(false);
    const warning = screen.getByText("Desactivarla romperá: WSL2, Docker Desktop.");
    expect(warning.className).toContain("text-danger-text");

    fireEvent.click(screen.getByText("Abrir Características"));
    expect(api.gamingOpen).not.toHaveBeenCalled();
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByText(/romperá: WSL2, Docker Desktop/)).toBeTruthy();
    fireEvent.click(within(dialog).getByText("Entiendo el riesgo, abrir"));
    expect(api.gamingOpen).toHaveBeenCalledWith("vmp", 0);
  });

  it("opens nothing when the confirmation is cancelled", async () => {
    vi.mocked(api.gamingSettings).mockResolvedValue({ windowsBuild: 19045, tarjetas: [vmp] });
    show("Ajustes");
    fireEvent.click(await screen.findByRole("button", { name: "Avanzado (con riesgo)" }));
    fireEvent.click(screen.getByText("Abrir Características"));
    fireEvent.click(within(await screen.findByRole("dialog")).getByText("Cancelar"));
    expect(api.gamingOpen).not.toHaveBeenCalled();
  });

  it("reads the states again when the window gets the focus back", async () => {
    show("Ajustes");
    await screen.findByText("Modo de juego");
    vi.mocked(api.gamingSettings).mockResolvedValue({
      windowsBuild: 19045,
      tarjetas: [card({ estado: { valor: "activado", detalle: "" } })],
    });
    await waitFor(() => expect(focus.fire).not.toBeNull());
    focus.fire?.();
    expect(await screen.findByText("Activado")).toBeTruthy();
  });

  it("labels every source with its type", async () => {
    vi.mocked(api.gamingSettings).mockResolvedValue({
      windowsBuild: 19045,
      tarjetas: [
        card({ fuentesDetalle: [source, { ...source, tipo: "contraste", url: "https://b" }] }),
      ],
    });
    show("Ajustes");
    fireEvent.click(await screen.findByRole("button", { name: "Fuentes (2)" }));
    expect(screen.getByText("Oficial")).toBeTruthy();
    expect(screen.getByText("Contraste")).toBeTruthy();
    fireEvent.click(screen.getAllByText("Doc oficial")[0]);
    expect(api.gamingOpenSource).toHaveBeenCalledWith(source.url);
  });
});

describe("Instalación fresca", () => {
  it("marks a step and shows it waiting for the restart", async () => {
    vi.mocked(api.gamingMark).mockResolvedValue(list(step({ estado: "pendiente-reinicio" })));
    show("Instalación fresca");
    fireEvent.click(await screen.findByRole("checkbox"));
    expect(await screen.findByText("Pendiente de reinicio")).toBeTruthy();
    expect(api.gamingMark).toHaveBeenCalledWith("drivers", true);
    expect(screen.getByText("0 de 1 pasos")).toBeTruthy();
  });

  it("does not let the user undo a step the app detected", async () => {
    vi.mocked(api.gamingChecklist).mockResolvedValue(list(step({ estado: "detectado" })));
    show("Instalación fresca");
    const box = (await screen.findByRole("checkbox")) as HTMLInputElement;
    expect(box.checked).toBe(true);
    expect(box.disabled).toBe(true);
  });

  it("resets only after the confirmation", async () => {
    vi.mocked(api.gamingReset).mockResolvedValue(list(step({})));
    show("Instalación fresca");
    fireEvent.click(await screen.findByText("Reiniciar checklist"));
    expect(api.gamingReset).not.toHaveBeenCalled();
    fireEvent.click(await screen.findByText("Reiniciar"));
    expect(api.gamingReset).toHaveBeenCalledTimes(1);
  });

  it("sends the risky step to its card instead of opening it", async () => {
    vi.mocked(api.gamingChecklist).mockResolvedValue(
      list(step({ id: "avanzado", ajuste: "vmp", opcional: true, reinicio: false })),
    );
    show("Instalación fresca");
    fireEvent.click(await screen.findByText("Ver advertencias en Ajustes"));
    expect(await screen.findByText("Modo de juego")).toBeTruthy();
    expect(api.gamingOpen).not.toHaveBeenCalled();
  });
});
