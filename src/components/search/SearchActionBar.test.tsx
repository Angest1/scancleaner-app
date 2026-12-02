// @vitest-environment jsdom
import {
  act,
  cleanup,
  fireEvent,
  render,
  renderHook,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useSearchSelection } from "../../hooks/useSearchSelection";
import type { SearchRow } from "../../lib/ipc";
import { SearchActionBar } from "./SearchActionBar";

afterEach(cleanup);

const row = (nodeId: number, over: Partial<SearchRow> = {}): SearchRow => ({
  driveRoot: "C:\\",
  nodeId,
  name: `f${nodeId}.txt`,
  fullPath: `C:\\f${nodeId}.txt`,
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

const IDLE = { searchId: 1, generation: 0, revalidate: async () => [] as SearchRow[] | null };

function bar(count: number, protectedCount: number) {
  const handlers = {
    onOpenLocation: vi.fn(),
    onProtect: vi.fn(),
    onDelete: vi.fn(),
    onMessage: vi.fn(),
    onClear: vi.fn(),
  };
  render(
    <SearchActionBar
      count={count}
      bytes={1000}
      protectedCount={protectedCount}
      busy={false}
      exportSource={{ kind: "search", searchId: 1, selection: [] }}
      {...handlers}
    />,
  );
  return handlers;
}

describe("SearchActionBar", () => {
  it("tells how many protected paths will not be touched and deletes only the rest", () => {
    const h = bar(3, 2);
    expect(screen.getByText(/2 rutas protegidas no se tocarán/)).toBeTruthy();
    const del = screen.getByRole("button", { name: /Eliminar 1 elemento/ });
    fireEvent.click(del);
    expect(h.onDelete).toHaveBeenCalledTimes(1);
  });

  it("cannot delete or protect when everything selected is protected", () => {
    const h = bar(2, 2);
    const del = screen.getByRole("button", { name: /Eliminar 0 elementos/ }) as HTMLButtonElement;
    expect(del.disabled).toBe(true);
    fireEvent.click(del);
    expect(h.onDelete).not.toHaveBeenCalled();
    expect((screen.getByRole("button", { name: /Proteger/ }) as HTMLButtonElement).disabled).toBe(
      true,
    );
    // Exporting what is protected is harmless.
    expect(
      (screen.getByRole("button", { name: /Exportar selección CSV/ }) as HTMLButtonElement)
        .disabled,
    ).toBe(false);
  });

  it("opens a location only for a single row", () => {
    bar(2, 0);
    expect(
      (screen.getByRole("button", { name: /Abrir ubicación/ }) as HTMLButtonElement).disabled,
    ).toBe(true);
  });
});

describe("useSearchSelection", () => {
  it("adds up the size and counts the protected rows", () => {
    const { result } = renderHook(() => useSearchSelection(IDLE));
    act(() => {
      result.current.toggle(row(1));
      result.current.toggle(row(2, { isProtected: true }));
    });
    expect(result.current.summary).toEqual({ count: 2, bytes: 200, protectedCount: 1 });
    act(() => result.current.toggle(row(1)));
    expect(result.current.summary.count).toBe(1);
  });

  it("selecting everything leaves out the rows that are gone from the index", () => {
    const { result } = renderHook(() => useSearchSelection(IDLE));
    act(() => result.current.replace([row(1), row(2, { gone: true })]));
    expect(result.current.rows.map((r) => r.nodeId)).toEqual([1]);
    act(() => result.current.clear());
    expect(result.current.summary.count).toBe(0);
  });

  it("keeps what is still a result when the same query is refreshed, found again by path", async () => {
    // After a refresh the numbers are other ones: the row is told apart by its path.
    const fresh = [row(41, { fullPath: "C:\\f1.txt", allocatedBytes: 500 }), row(42)];
    const props = {
      searchId: 1,
      generation: 0,
      revalidate: async () => fresh as SearchRow[] | null,
    };
    const { result, rerender } = renderHook((p) => useSearchSelection(p), { initialProps: props });
    act(() => {
      result.current.toggle(row(1)); // still there, now with another number and size
      result.current.toggle(row(3)); // vanished
    });
    expect(result.current.summary.count).toBe(2);

    rerender({ ...props, searchId: 2 });
    await waitFor(() => expect(result.current.summary.count).toBe(1));
    expect(result.current.rows[0]).toMatchObject({ nodeId: 41, allocatedBytes: 500 });
  });

  it("is settling until the rows are checked against the refreshed results", async () => {
    let finish: (rows: SearchRow[]) => void = () => {};
    const revalidate = () =>
      new Promise<SearchRow[] | null>((resolve) => {
        finish = resolve;
      });
    const props = { searchId: 1, generation: 0, revalidate };
    const { result, rerender } = renderHook((p) => useSearchSelection(p), { initialProps: props });
    act(() => result.current.toggle(row(1)));
    expect(result.current.settling).toBe(false);

    rerender({ ...props, searchId: 2 });
    // The numbers of the rows may name other items now: the actions wait.
    expect(result.current.settling).toBe(true);
    await act(async () => finish([row(1)]));
    expect(result.current.settling).toBe(false);
    expect(result.current.summary.count).toBe(1);
  });

  it("asks only for the selected paths, not for the list", async () => {
    const revalidate = vi.fn(async () => [row(1)] as SearchRow[] | null);
    const props = { searchId: 1, generation: 0, revalidate };
    const { result, rerender } = renderHook((p) => useSearchSelection(p), { initialProps: props });
    act(() => result.current.toggle(row(1)));
    rerender({ ...props, searchId: 2 });
    await waitFor(() => expect(revalidate).toHaveBeenCalledTimes(1));
    expect(revalidate).toHaveBeenCalledWith([row(1).fullPath]);
  });

  it("keeps the selection and waits for the next result when the check was replaced", async () => {
    const revalidate = vi
      .fn<(paths: string[]) => Promise<SearchRow[] | null>>()
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce([row(41, { fullPath: row(1).fullPath })]);
    const props = { searchId: 1, generation: 0, revalidate };
    const { result, rerender } = renderHook((p) => useSearchSelection(p), { initialProps: props });
    act(() => result.current.toggle(row(1)));
    rerender({ ...props, searchId: 2 });
    await waitFor(() => expect(revalidate).toHaveBeenCalledTimes(1));
    // Nothing is emptied, and the actions keep waiting for a result that can be trusted.
    expect(result.current.summary.count).toBe(1);
    expect(result.current.settling).toBe(true);
    rerender({ ...props, searchId: 3 });
    await waitFor(() => expect(result.current.settling).toBe(false));
    expect(result.current.rows[0]).toMatchObject({ nodeId: 41 });
  });

  it("selects by path, so a row that comes back with another number is still selected", () => {
    const { result } = renderHook(() => useSearchSelection(IDLE));
    act(() => result.current.toggle(row(1)));
    // The same file after a refresh, with another number: toggling it takes it off.
    act(() => result.current.toggle(row(77, { fullPath: row(1).fullPath })));
    expect(result.current.summary.count).toBe(0);
  });

  it("drops the selection when the results are those of another query", async () => {
    const revalidate = vi.fn(async () => [row(1)] as SearchRow[] | null);
    const props = { searchId: 1, generation: 0, revalidate };
    const { result, rerender } = renderHook((p) => useSearchSelection(p), { initialProps: props });
    act(() => result.current.toggle(row(1)));
    rerender({ ...props, searchId: 2, generation: 1 });
    await waitFor(() => expect(result.current.summary.count).toBe(0));
    expect(revalidate).not.toHaveBeenCalled();
  });
});
