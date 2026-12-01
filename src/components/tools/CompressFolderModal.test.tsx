// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { nativeToolsApi } from "../../lib/ipcNativeTools";
import { CompressFolderModal } from "./CompressFolderModal";

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("../../lib/ipcNativeTools", () => ({
  nativeToolsApi: {
    compressPreview: vi.fn(),
    compressExecute: vi.fn(),
    compressCancel: vi.fn(),
    compressMeasure: vi.fn(),
  },
}));

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("CompressFolderModal while it runs", () => {
  it("closing the window keeps the job reachable and cancellable", async () => {
    vi.mocked(nativeToolsApi.compressPreview).mockResolvedValue({
      path: "C:data",
      files: 2,
      logicalBytes: 10,
      allocatedBytes: 8192,
    });
    vi.mocked(nativeToolsApi.compressExecute).mockReturnValue(new Promise(() => {}));
    const onClose = vi.fn();
    render(<CompressFolderModal path="C:\data" onClose={onClose} />);

    fireEvent.click(await screen.findByRole("checkbox"));
    fireEvent.click(screen.getByRole("button", { name: /Comprimir/ }));
    await screen.findByRole("progressbar");

    await act(async () => {
      fireEvent.keyDown(window, { key: "Escape" });
      await new Promise((r) => setTimeout(r, 250));
    });
    // The window is gone, the job is not: Show and Cancel are there.
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(onClose).not.toHaveBeenCalled();
    const status = screen.getByRole("status");
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(nativeToolsApi.compressCancel).toHaveBeenCalled();
    expect(status.textContent).toMatch(/Comprimiendo/);

    fireEvent.click(screen.getByRole("button", { name: "Mostrar" }));
    expect(await screen.findByRole("dialog")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Cancelar" })).toBeTruthy();
  });
});
