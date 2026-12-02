// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { SearchRow, SearchSummary } from "../../lib/ipc";
import { SearchHost } from "./SearchHost";

const api = vi.hoisted(() => ({
  searchRun: vi.fn(),
  searchPage: vi.fn(),
  searchRevalidate: vi.fn(),
  searchExport: vi.fn(),
  protectionAdd: vi.fn(),
  openInExplorer: vi.fn(),
}));
vi.mock("../../lib/ipc", async (importOriginal) => {
  const real = await importOriginal<typeof import("../../lib/ipc")>();
  return { ...real, api: { ...real.api, ...api } };
});
// jsdom has no layout: render the first rows, which is all these tests look at.
vi.mock("@tanstack/react-virtual", () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getTotalSize: () => count * 44,
    getVirtualItems: () =>
      Array.from({ length: Math.min(count, 10) }, (_, index) => ({ index, start: 0 })),
  }),
}));

const row = (nodeId: number, over: Partial<SearchRow> = {}): SearchRow => ({
  driveRoot: "C:\\",
  nodeId,
  name: `f${nodeId}.txt`,
  fullPath: `C:\\d\\f${nodeId}.txt`,
  kind: "file",
  allocatedBytes: 100,
  logicalBytes: 100,
  lastWriteTs: 0,
  typeCat: "other",
  originCat: "other",
  isProtected: false,
  protectionReason: null,
  isCloudOnly: false,
  isCompressed: false,
  isHidden: false,
  isSystem: false,
  gone: false,
  ...over,
});

const summary = (searchId: number, shown: number): SearchSummary => ({
  searchId,
  totalMatches: shown,
  fileMatches: shown,
  folderMatches: 0,
  totalBytes: shown * 100,
  shown,
  truncated: false,
  emptyQuery: false,
  cancelled: false,
  elapsedMs: 3,
});

/** The engine answers with these rows, whatever the page asked for. */
function engineHolds(rows: SearchRow[]) {
  let id = 0;
  api.searchRun.mockImplementation(async () => summary(++id, rows.length));
  api.searchPage.mockImplementation(async (_id: number, offset: number, limit: number) =>
    rows.slice(offset, offset + limit),
  );
  api.searchRevalidate.mockImplementation(async (_id: number, paths: string[]) =>
    rows.filter((r) => paths.includes(r.fullPath)),
  );
}

function host() {
  const props = {
    open: true,
    focusSignal: 0,
    coveredByCleanup: false,
    syncRevision: 0,
    drives: ["C:\\"],
    savedSearches: [],
    onSavedChange: vi.fn(),
    onClose: vi.fn(),
    onDelete: vi.fn(),
    onToast: vi.fn(),
  };
  const view = render(<SearchHost {...props} />);
  return {
    props,
    view,
    rerender: (next: Partial<typeof props>) => view.rerender(<SearchHost {...props} {...next} />),
  };
}

async function search(text: string) {
  fireEvent.change(screen.getByRole("searchbox"), { target: { value: text } });
  await screen.findByRole("list", { name: "Resultados de la búsqueda" });
}

const selectAll = async () => {
  fireEvent.click(
    await screen.findByRole("checkbox", { name: "Seleccionar todos los resultados" }),
  );
};

beforeEach(() => {
  api.protectionAdd.mockResolvedValue([]);
});
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("SearchHost", () => {
  it("shows the protected rows but does not hand them to the delete", async () => {
    engineHolds([
      row(1, { isProtected: true, protectionReason: "Carpeta del sistema" }),
      row(2),
      row(3),
    ]);
    const { props } = host();
    await search("txt");

    // Visible, with the lock.
    await screen.findByText("f1.txt");
    expect(screen.getByTitle("Carpeta del sistema")).toBeTruthy();

    await selectAll();
    await screen.findByText(/1 ruta protegida no se tocará/);
    fireEvent.click(screen.getByRole("button", { name: /Eliminar 2 elementos/ }));

    expect(props.onDelete).toHaveBeenCalledTimes(1);
    const targets = props.onDelete.mock.calls[0][0] as { path: string }[];
    expect(targets.map((t) => t.path)).toEqual(["C:\\d\\f2.txt", "C:\\d\\f3.txt"]);
  });

  it("keeps what is selected when the index changes and the same search is run again", async () => {
    engineHolds([row(1), row(2), row(3)]);
    const { rerender } = host();
    await search("txt");
    fireEvent.click(await screen.findByRole("checkbox", { name: "Seleccionar f2.txt" }));
    await screen.findByText(/1 seleccionado/);

    // The index changes: the engine answers again, with the numbers of the rows moved around.
    api.searchRun.mockClear();
    engineHolds([
      row(30, { fullPath: "C:\\d\\f2.txt", name: "f2.txt" }),
      row(31, { name: "g.txt", fullPath: "C:\\d\\g.txt" }),
    ]);
    rerender({ syncRevision: 1 });
    await waitFor(() => expect(api.searchRun).toHaveBeenCalledTimes(1), { timeout: 4_000 });
    await screen.findByText("g.txt", {}, { timeout: 4_000 });

    expect(screen.getByText(/1 seleccionado/)).toBeTruthy();
    expect(
      screen.getByRole<HTMLInputElement>("checkbox", { name: "Seleccionar f2.txt" }).checked,
    ).toBe(true);
    // What vanished is not selected any more, and the list did not flash empty in between.
    expect(screen.queryByText("f1.txt")).toBeNull();
  });

  it("clears the selection when the text changes", async () => {
    engineHolds([row(1), row(2)]);
    host();
    await search("txt");
    await selectAll();
    await screen.findByText(/2 seleccionados/);
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "txt2" } });
    await waitFor(() => expect(screen.queryByText(/2 seleccionados/)).toBeNull());
  });

  it("protects only the outermost items of the selection", async () => {
    engineHolds([
      row(1, { kind: "dir", name: "d", fullPath: "C:\\d" }),
      row(2, { fullPath: "C:\\d\\inside.txt", name: "inside.txt" }),
      row(3, { fullPath: "C:\\other.txt", name: "other.txt" }),
    ]);
    const { props } = host();
    await search("d");
    await selectAll();
    fireEvent.click(await screen.findByRole("button", { name: /Proteger/ }));
    await waitFor(() => expect(props.onToast).toHaveBeenCalled());

    expect(api.protectionAdd.mock.calls.map((c) => [c[0], c[1]])).toEqual([
      ["C:\\d", "carpeta-recursiva"],
      ["C:\\other.txt", "archivo"],
    ]);
  });

  it("does not make hundreds of protection writes in a row, and says why", async () => {
    engineHolds(Array.from({ length: 250 }, (_, i) => row(i + 1)));
    const { props } = host();
    await search("txt");
    await selectAll();
    fireEvent.click(await screen.findByRole("button", { name: /Proteger/ }, { timeout: 4_000 }));

    expect(api.protectionAdd).not.toHaveBeenCalled();
    expect(props.onToast).toHaveBeenCalledWith(expect.stringContaining("200"));
  });
});
