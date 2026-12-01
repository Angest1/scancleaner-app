// @vitest-environment jsdom
import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { clearExplorerFolder, peekExplorerFolder } from "../lib/ipcHistory";
import { useBackgroundRequests } from "./useBackgroundRequests";
import { useRequestedFolder } from "./useExplorerGrowth";

const handlers = vi.hoisted(() => new Map<string, () => void>());
const api = vi.hoisted(() => ({ backgroundTakeRequest: vi.fn(), resolveValidNode: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, cb: () => void) => {
    handlers.set(name, cb);
    return () => handlers.delete(name);
  }),
}));
vi.mock("../lib/ipc", () => ({ api }));

const none = { page: null, prompt: null };
const onSettings = () => {};

beforeEach(() => {
  api.backgroundTakeRequest.mockResolvedValue(none);
  api.resolveValidNode.mockResolvedValue([7, true, ""]);
});
afterEach(() => {
  cleanup();
  clearExplorerFolder();
  vi.clearAllMocks();
});

const ask = async (folder: string) => {
  api.backgroundTakeRequest.mockResolvedValueOnce({ ...none, folder });
  await act(async () => handlers.get("background-request")?.());
};

describe("folder asked by Explorer's menu", () => {
  it("opens in the treemap, also while it is already showing", async () => {
    const onPage = vi.fn();
    renderHook(() => useBackgroundRequests(onPage, onSettings));
    const openNode = vi.fn();
    const selectDrive = vi.fn();
    renderHook(() => useRequestedFolder("C:\\", openNode, selectDrive));
    await act(async () => {});

    await ask("C:\\Mis cosas\\ñandú");
    expect(onPage).toHaveBeenCalledWith("explorer");
    expect(api.resolveValidNode).toHaveBeenCalledWith("C:\\Mis cosas\\ñandú", "C:\\");
    expect(openNode).toHaveBeenCalledWith(7);
    expect(selectDrive).not.toHaveBeenCalled();
    expect(peekExplorerFolder()).toBeNull();
  });

  it("selects its drive once, and opens the folder when the drive is ready", async () => {
    renderHook(() => useBackgroundRequests(() => {}, onSettings));
    await act(async () => {});
    const openNode = vi.fn();
    const selectDrive = vi.fn();
    const { rerender } = renderHook(
      ({ root }: { root: string | null }) =>
        // A new function each time, as when the list of drives changes during the scan.
        useRequestedFolder(root, openNode, (r) => selectDrive(r)),
      { initialProps: { root: null as string | null } },
    );
    await ask("D:\\a");
    rerender({ root: null });
    expect(selectDrive).toHaveBeenCalledTimes(1);
    expect(selectDrive).toHaveBeenCalledWith("D:\\");
    expect(openNode).not.toHaveBeenCalled();

    rerender({ root: "D:\\" });
    await act(async () => {});
    expect(api.resolveValidNode).toHaveBeenCalledWith("D:\\a", "D:\\");
    expect(openNode).toHaveBeenCalledWith(7);
  });
});
