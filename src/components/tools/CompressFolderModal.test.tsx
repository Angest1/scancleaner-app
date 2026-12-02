// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { CompressProvider, useCompressFolder } from "../../hooks/useCompressFolder";
import { type CompressResult, nativeToolsApi } from "../../lib/ipcNativeTools";
import { CompressFolderModal } from "./CompressFolderModal";

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("../../lib/ipcNativeTools", () => ({
  nativeToolsApi: {
    compressPreview: vi.fn(),
    compressExecute: vi.fn(),
    compressCancel: vi.fn(),
  },
}));

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

/** Two "pages" that can ask to compress; switching unmounts the one that asked, as the app does. */
function Pages() {
  const [page, setPage] = useState<"a" | "b">("a");
  const { open } = useCompressFolder();
  return (
    <div>
      <button type="button" onClick={() => setPage(page === "a" ? "b" : "a")}>
        switch
      </button>
      {page === "a" ? <p>page A</p> : <p>page B</p>}
      <button type="button" onClick={() => open("C:one")}>
        compress one
      </button>
      <button type="button" onClick={() => open("C:\two")}>
        compress two
      </button>
    </div>
  );
}

function setup(execute: Promise<CompressResult>) {
  vi.mocked(nativeToolsApi.compressPreview).mockImplementation(async (path) => ({
    path,
    files: 2,
    logicalBytes: 10,
    allocatedBytes: 8192,
  }));
  vi.mocked(nativeToolsApi.compressExecute).mockReturnValue(execute);
  render(
    <CompressProvider>
      <Pages />
      <CompressFolderModal />
    </CompressProvider>,
  );
}

async function startRunning() {
  fireEvent.click(screen.getByText("compress one"));
  fireEvent.click(await screen.findByRole("checkbox"));
  fireEvent.click(screen.getByRole("button", { name: /Comprimir/ }));
  await screen.findByRole("progressbar");
}

describe("CompressFolderModal while it runs", () => {
  it("closing the window keeps the job reachable and cancellable", async () => {
    setup(new Promise(() => {}));
    await startRunning();

    await act(async () => {
      fireEvent.keyDown(window, { key: "Escape" });
      await new Promise((r) => setTimeout(r, 250));
    });
    expect(screen.queryByRole("dialog")).toBeNull();
    const status = screen.getByRole("status");
    expect(status.textContent).toMatch(/Comprimiendo/);
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(nativeToolsApi.compressCancel).toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Mostrar" }));
    expect(await screen.findByRole("dialog")).toBeTruthy();
  });

  it("changing page keeps Cancel and the result", async () => {
    let finish: (r: CompressResult) => void = () => {};
    setup(
      new Promise((resolve) => {
        finish = resolve;
      }),
    );
    await startRunning();

    fireEvent.click(screen.getByText("switch"));
    expect(screen.getByText("page B")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Cancelar" })).toBeTruthy();

    await act(async () => {
      finish({
        path: "C:one",
        status: "completed",
        detail: null,
        beforeBytes: 8192,
        afterBytes: 4096,
      });
    });
    fireEvent.click(screen.getByText("switch"));
    expect(await screen.findByText(/Compresión terminada/)).toBeTruthy();
  });

  it("asking to compress another folder shows the current one instead of replacing it", async () => {
    setup(new Promise(() => {}));
    await startRunning();
    await act(async () => {
      fireEvent.keyDown(window, { key: "Escape" });
      await new Promise((r) => setTimeout(r, 250));
    });
    expect(screen.queryByRole("dialog")).toBeNull();

    fireEvent.click(screen.getByText("compress two"));
    expect(await screen.findByRole("dialog")).toBeTruthy();
    expect(screen.getByText("C:one")).toBeTruthy();
    expect(screen.queryByText("C:\two")).toBeNull();
    expect(nativeToolsApi.compressPreview).toHaveBeenCalledTimes(1);
    expect(nativeToolsApi.compressPreview).toHaveBeenCalledWith("C:one");
  });
});
