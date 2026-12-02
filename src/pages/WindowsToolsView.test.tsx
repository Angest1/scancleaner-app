// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { type NativeToolsReport, nativeToolsApi } from "../lib/ipcNativeTools";
import { WindowsToolsView } from "./WindowsToolsView";

vi.mock("../lib/ipcNativeTools", () => ({
  nativeToolsApi: { report: vi.fn(), open: vi.fn() },
}));

const base: NativeToolsReport = {
  isElevated: false,
  shadow: { status: "needs_admin", entries: [] },
  windowsOld: { exists: false, path: null, allocatedBytes: null },
  compactOs: { status: "ok", text: "El sistema no está en un estado compacto." },
};

beforeEach(() => {
  vi.mocked(nativeToolsApi.open).mockResolvedValue(undefined);
});
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("WindowsToolsView", () => {
  it("without admin the shadow card asks for permissions and shows no figure", async () => {
    vi.mocked(nativeToolsApi.report).mockResolvedValue(base);
    render(<WindowsToolsView onToast={() => {}} />);
    const card = await screen.findByRole("region", {
      name: /restore points|puntos de restauración/i,
    });
    expect(card.textContent).toMatch(/Requires permissions|Requiere permisos/);
    expect(card.textContent).not.toMatch(/used|usados/);
  });

  it("shows the reading of each volume when the read worked", async () => {
    vi.mocked(nativeToolsApi.report).mockResolvedValue({
      ...base,
      isElevated: true,
      shadow: {
        status: "ok",
        entries: [{ drive: "C:\\", usedBytes: 1_073_741_824, allocatedBytes: 0, maxBytes: null }],
      },
    });
    render(<WindowsToolsView onToast={() => {}} />);
    await waitFor(() => expect(screen.getByText(/C:\\: .*GB/)).toBeTruthy());
  });

  it("shows the text of CompactOS as the tool printed it and Windows.old only when it exists", async () => {
    vi.mocked(nativeToolsApi.report).mockResolvedValue({
      ...base,
      windowsOld: { exists: true, path: "C:Windows.old", allocatedBytes: null },
    });
    render(<WindowsToolsView onToast={() => {}} />);
    expect(await screen.findByText(/El sistema no está en un estado compacto\./)).toBeTruthy();
    const old = screen.getByRole("region", { name: /Windows\.old/ });
    expect(old.textContent).toMatch(/size not indexed|tamaño sin indexar/);
  });

  it("opens the native tools from the buttons", async () => {
    vi.mocked(nativeToolsApi.report).mockResolvedValue(base);
    render(<WindowsToolsView onToast={() => {}} />);
    await screen.findByRole("region", { name: /Windows\.old/ });
    fireEvent.click(
      screen.getByRole("button", { name: /Open System Protection|Abrir Protección del sistema/ }),
    );
    expect(nativeToolsApi.open).toHaveBeenCalledWith("system_protection");
    fireEvent.click(
      screen.getByRole("button", {
        name: /Open Storage settings|Abrir Configuración de almacenamiento/,
      }),
    );
    expect(nativeToolsApi.open).toHaveBeenCalledWith("storage_settings");
  });
});
