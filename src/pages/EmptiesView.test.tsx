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
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useEmpties } from "../hooks/useEmpties";
import { type EmptiesResult, emptiesApi } from "../lib/ipcEmpties";
import { EmptiesView } from "./EmptiesView";

vi.mock("../lib/ipcEmpties", () => ({
  emptiesApi: { scan: vi.fn(), preview: vi.fn(), execute: vi.fn() },
}));

const item = (path: string) => ({
  path,
  kind: "file" as const,
  state: "empty" as const,
  target: null,
  deletable: true,
  modifiedTs: 0,
});
const result: EmptiesResult = {
  scanId: 1,
  total: 2,
  markers: [".gitkeep"],
  skippedRoots: [],
  items: [item(String.raw`C:\a.txt`), item(String.raw`C:\b.txt`)],
};

beforeEach(() => {
  window.localStorage.clear();
  vi.mocked(emptiesApi.scan).mockResolvedValue(result);
});
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("EmptiesView", () => {
  it("does not save an empty marker list on the first scan, so the defaults stay", async () => {
    const first = render(<EmptiesView />);
    fireEvent.click(screen.getByRole("button", { name: /Buscar elementos vacíos/ }));
    await waitFor(() => expect(emptiesApi.scan).toHaveBeenCalledWith(null));
    expect(window.localStorage.getItem("scancleaner.empties.markers")).toBeNull();
    first.unmount();

    render(<EmptiesView />);
    fireEvent.click(screen.getByRole("button", { name: /Buscar elementos vacíos/ }));
    await waitFor(() => expect(emptiesApi.scan).toHaveBeenCalledTimes(2));
    expect(vi.mocked(emptiesApi.scan).mock.calls[1][0]).toBeNull();
  });

  it("ignores an empty list saved by an earlier version", async () => {
    window.localStorage.setItem("scancleaner.empties.markers", "");
    render(<EmptiesView />);
    fireEvent.click(screen.getByRole("button", { name: /Buscar elementos vacíos/ }));
    await waitFor(() => expect(emptiesApi.scan).toHaveBeenCalledWith(null));
  });
});

describe("useEmpties", () => {
  it("drops the rows the pipeline removed for good as well as the recycled ones", async () => {
    vi.mocked(emptiesApi.preview).mockResolvedValue({
      planId: "p",
      mode: "permanent",
      items: [],
      blockedItems: [],
      totalBytes: 0,
      warnings: [],
    } as never);
    vi.mocked(emptiesApi.execute).mockResolvedValue({
      outcomes: [
        { path: String.raw`C:\a.txt`, bytes: 0, status: "deleted_permanent", detail: null },
        { path: String.raw`C:\b.txt`, bytes: 0, status: "failed", detail: "x" },
      ],
    } as never);
    const { result: hook } = renderHook(() => useEmpties());
    act(() => hook.current.scan(null));
    await waitFor(() => expect(hook.current.result?.items).toHaveLength(2));
    act(() => hook.current.preview("permanent"));
    await waitFor(() => expect(hook.current.plan).not.toBeNull());
    act(() => hook.current.execute(true));
    await waitFor(() =>
      expect(hook.current.result?.items.map((i) => i.path)).toEqual([String.raw`C:\b.txt`]),
    );
  });
});
