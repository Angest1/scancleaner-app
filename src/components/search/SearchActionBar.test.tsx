// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, renderHook, screen } from "@testing-library/react";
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

function bar(count: number, protectedCount: number) {
  const handlers = {
    onOpenLocation: vi.fn(),
    onProtect: vi.fn(),
    onDelete: vi.fn(),
    onExport: vi.fn(),
    onClear: vi.fn(),
  };
  render(
    <SearchActionBar
      count={count}
      bytes={1000}
      protectedCount={protectedCount}
      busy={false}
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
      (screen.getByRole("button", { name: /Exportar selección/ }) as HTMLButtonElement).disabled,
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
    const { result } = renderHook(() => useSearchSelection());
    act(() => {
      result.current.toggle(row(1));
      result.current.toggle(row(2, { isProtected: true }));
    });
    expect(result.current.summary).toEqual({ count: 2, bytes: 200, protectedCount: 1 });
    act(() => result.current.toggle(row(1)));
    expect(result.current.summary.count).toBe(1);
  });

  it("selecting everything leaves out the rows that are gone from the index", () => {
    const { result } = renderHook(() => useSearchSelection());
    act(() => result.current.replace([row(1), row(2, { gone: true })]));
    expect(result.current.rows.map((r) => r.nodeId)).toEqual([1]);
    act(() => result.current.clear());
    expect(result.current.summary.count).toBe(0);
  });
});
