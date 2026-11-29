// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../lib/ipc";
import type { PreinstalledApp } from "../lib/ipcScheduledTypes";
import { PreinstalledAppsView } from "./PreinstalledAppsView";

// jsdom has no layout: render every row.
vi.mock("@tanstack/react-virtual", () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getTotalSize: () => count * 58,
    getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, start: 0 })),
  }),
}));
vi.mock("../lib/ipc", () => ({
  api: {
    preinstalledList: vi.fn(),
    preinstalledRemove: vi.fn(),
    createRestorePoint: vi.fn(),
    openStore: vi.fn(),
  },
}));

const app = (name: string, lockedReason: string | null): PreinstalledApp => ({
  fullName: `${name}_1_x64`,
  familyName: `${name}_pub`,
  name,
  publisher: "Contoso",
  version: "1.0.0.0",
  sizeBytes: 1024,
  isSystem: lockedReason !== null,
  installLocation: null,
  lockedReason,
});

const checkbox = (name: string) => screen.getByLabelText(`Seleccionar ${name}`) as HTMLInputElement;

async function openDialog() {
  render(<PreinstalledAppsView />);
  await screen.findByText("Tiempo");
  fireEvent.click(checkbox("Tiempo"));
  fireEvent.click(screen.getByText(/Desinstalar seleccionadas/));
}

describe("PreinstalledAppsView", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(api.preinstalledList).mockResolvedValue([
      app("Tiempo", null),
      app("Tienda", "Protegido: Microsoft Store."),
    ]);
    vi.mocked(api.preinstalledRemove).mockResolvedValue([]);
  });
  afterEach(cleanup);

  it("locks protected packages with their reason", async () => {
    render(<PreinstalledAppsView />);
    await screen.findByText("Tiempo");
    fireEvent.click(screen.getByRole("tab", { name: /Todos/ }));
    expect(checkbox("Tienda").disabled).toBe(true);
    expect(checkbox("Tiempo").disabled).toBe(false);
    expect(screen.getByText(/Protegido: Microsoft Store/)).toBeTruthy();
  });

  it("creates the restore point before removing", async () => {
    const order: string[] = [];
    vi.mocked(api.createRestorePoint).mockImplementation(async () => {
      order.push("punto");
    });
    vi.mocked(api.preinstalledRemove).mockImplementation(async () => {
      order.push("desinstalar");
      return [];
    });
    await openDialog();
    fireEvent.click(screen.getByText("Desinstalar"));
    await waitFor(() => expect(order).toEqual(["punto", "desinstalar"]));
    expect(api.preinstalledRemove).toHaveBeenCalledWith(["Tiempo_1_x64"]);
  });

  it("removes nothing when the restore point fails until the user continues", async () => {
    vi.mocked(api.createRestorePoint).mockRejectedValue("Protección desactivada.");
    await openDialog();
    fireEvent.click(screen.getByText("Desinstalar"));
    const go = await screen.findByText("Continuar sin punto de restauración");
    expect(api.preinstalledRemove).not.toHaveBeenCalled();
    fireEvent.click(go);
    await waitFor(() => expect(api.preinstalledRemove).toHaveBeenCalledTimes(1));
  });

  it("does not remove anything if the dialog was closed during the restore point", async () => {
    let finish: () => void = () => {};
    vi.mocked(api.createRestorePoint).mockReturnValue(
      new Promise<void>((resolve) => {
        finish = resolve;
      }),
    );
    await openDialog();
    fireEvent.click(screen.getByText("Desinstalar"));
    fireEvent.click(await screen.findByText("Cancelar"));
    finish();
    await new Promise((r) => setTimeout(r, 0));
    expect(api.preinstalledRemove).not.toHaveBeenCalled();
  });
});
