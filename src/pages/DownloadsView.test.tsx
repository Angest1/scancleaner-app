// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { type DownloadItem, type DownloadsResult, downloadsApi } from "../lib/ipcDownloads";
import { DownloadsView } from "./DownloadsView";

vi.mock("../lib/ipcDownloads", () => ({
  downloadsApi: { scan: vi.fn(), preview: vi.fn(), execute: vi.fn() },
}));

// jsdom has no layout: render every row, which is all these tests look at.
vi.mock("@tanstack/react-virtual", () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getTotalSize: () => count * 48,
    getVirtualItems: () =>
      Array.from({ length: count }, (_, index) => ({ index, start: index * 48, size: 48 })),
  }),
}));

const item = (path: string, extra: Partial<DownloadItem> = {}): DownloadItem => ({
  path,
  group: "installer",
  level: "revisar",
  size: 2048,
  modifiedTs: 1_600_000_000,
  installed: false,
  extracted: false,
  deletable: true,
  ...extra,
});
const result = (extra: Partial<DownloadsResult> = {}): DownloadsResult => ({
  scanId: 1,
  total: 2,
  minAgeDays: 30,
  notice: null,
  items: [
    item(String.raw`D:\Descargas\a.exe`, { installed: true }),
    item(String.raw`D:\Descargas\b.zip.crdownload`, { group: "incomplete", level: "seguro" }),
  ],
  ...extra,
});

beforeEach(() => {
  window.localStorage.clear();
  vi.mocked(downloadsApi.scan).mockResolvedValue(result());
});
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("DownloadsView", () => {
  it("scans with the default age, labels what is installed and chooses nothing", async () => {
    render(<DownloadsView />);
    fireEvent.click(screen.getByRole("button", { name: /Buscar en Descargas/ }));
    await waitFor(() => expect(downloadsApi.scan).toHaveBeenCalledWith(30));
    expect(await screen.findByText("Ya instalado")).toBeTruthy();
    for (const box of screen.getAllByRole("checkbox")) {
      expect((box as HTMLInputElement).checked).toBe(false);
    }
    expect(
      (screen.getByRole("button", { name: /Enviar a la Papelera/ }) as HTMLButtonElement).disabled,
    ).toBe(true);
  });

  it("saves the age and does not scan with one outside the allowed range", async () => {
    render(<DownloadsView />);
    const age = screen.getByRole("spinbutton");
    fireEvent.change(age, { target: { value: "0" } });
    expect(
      (screen.getByRole("button", { name: /Buscar en Descargas/ }) as HTMLButtonElement).disabled,
    ).toBe(true);
    fireEvent.change(age, { target: { value: "90" } });
    fireEvent.click(screen.getByRole("button", { name: /Buscar en Descargas/ }));
    await waitFor(() => expect(downloadsApi.scan).toHaveBeenCalledWith(90));
    expect(window.localStorage.getItem("scancleaner.downloads.minAgeDays")).toBe("90");
  });

  it("shows a notice and no list when the folder is not safe to look in", async () => {
    vi.mocked(downloadsApi.scan).mockResolvedValue(
      result({ notice: "unsafe", total: 0, items: [] }),
    );
    render(<DownloadsView />);
    fireEvent.click(screen.getByRole("button", { name: /Buscar en Descargas/ }));
    expect(await screen.findByText(/raíz de una unidad/)).toBeTruthy();
    expect(screen.queryAllByRole("checkbox")).toHaveLength(0);
  });

  it("does not let an unfinished download be chosen while its browser is open", async () => {
    vi.mocked(downloadsApi.scan).mockResolvedValue(
      result({
        items: [
          item(String.raw`D:\Descargas\c.crdownload`, { group: "incomplete", deletable: false }),
        ],
      }),
    );
    render(<DownloadsView />);
    fireEvent.click(screen.getByRole("button", { name: /Buscar en Descargas/ }));
    const box = (await screen.findByRole("checkbox")) as HTMLInputElement;
    expect(box.disabled).toBe(true);
  });
});
