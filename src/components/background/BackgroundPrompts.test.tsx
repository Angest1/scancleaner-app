// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, renderHook, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useBackgroundRequests } from "../../hooks/useBackgroundRequests";
import { DEFAULT_SETTINGS } from "../../lib/appSettings";
import { api } from "../../lib/ipc";
import type { BackgroundPrompt, BackgroundRequest } from "../../lib/ipcBackgroundTypes";
import { BackgroundPrompts } from "./BackgroundPrompts";

const handlers = vi.hoisted(() => new Map<string, (ev: { payload: unknown }) => void>());
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, cb: (ev: { payload: unknown }) => void) => {
    handlers.set(name, cb);
    return () => handlers.delete(name);
  }),
}));
vi.mock("../../lib/ipc", () => ({
  api: {
    backgroundTakeRequest: vi.fn(),
    backgroundCloseChoice: vi.fn(),
    backgroundQuitChoice: vi.fn(),
    backgroundQuickClean: vi.fn(),
  },
}));

const click = (name: string) => fireEvent.click(screen.getByRole("button", { name }));

function show(prompt: BackgroundPrompt) {
  const onDone = vi.fn();
  const onToast = vi.fn();
  render(<BackgroundPrompts prompt={prompt} onDone={onDone} onToast={onToast} />);
  return { onDone, onToast };
}

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(api.backgroundCloseChoice).mockResolvedValue(undefined);
  vi.mocked(api.backgroundQuitChoice).mockResolvedValue(undefined);
  vi.mocked(api.backgroundQuickClean).mockResolvedValue(undefined);
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("close dialog", () => {
  it("goes to the tray and remembers it unless the box is cleared", () => {
    const { onDone } = show({ kind: "close" });
    click("Minimizar a la bandeja");
    expect(api.backgroundCloseChoice).toHaveBeenCalledWith(true, true);
    expect(onDone).toHaveBeenCalledTimes(1);
  });

  it("leaves without remembering it", () => {
    show({ kind: "close" });
    fireEvent.click(screen.getByRole("checkbox", { name: /Recordar mi elección/ }));
    click("Salir");
    expect(api.backgroundCloseChoice).toHaveBeenCalledWith(false, false);
  });

  it("does nothing when it is dismissed", () => {
    vi.useFakeTimers();
    const { onDone } = show({ kind: "close" });
    click("Cerrar diálogo");
    act(() => void vi.advanceTimersByTime(200));
    expect(onDone).toHaveBeenCalledTimes(1);
    expect(api.backgroundCloseChoice).not.toHaveBeenCalled();
  });

  it("shows why the choice could not be saved", async () => {
    vi.mocked(api.backgroundCloseChoice).mockRejectedValue("disco lleno");
    const { onToast } = show({ kind: "close" });
    click("Minimizar a la bandeja");
    await vi.waitFor(() => expect(onToast).toHaveBeenCalledWith("disco lleno"));
  });
});

describe("leaving during a cleanup", () => {
  it.each([
    ["Esperar a que termine", "wait"],
    ["Detener después del ítem actual", "stop"],
    ["Cancelar", "cancel"],
  ])("%s", (label, choice) => {
    show({ kind: "quit_busy" });
    click(label);
    expect(api.backgroundQuitChoice).toHaveBeenCalledWith(choice);
  });

  it("stays open when it is dismissed", () => {
    vi.useFakeTimers();
    show({ kind: "quit_busy" });
    fireEvent.keyDown(window, { key: "Escape" });
    act(() => void vi.advanceTimersByTime(200));
    expect(api.backgroundQuitChoice).toHaveBeenCalledWith("cancel");
  });
});

describe("quick cleanup", () => {
  it("cleans only after the confirmation", () => {
    show({ kind: "quick_clean", bytes: 5 * 1024 ** 3 });
    expect(screen.getByText(/5[.,]0+ GB|5 GB/)).toBeTruthy();
    expect(api.backgroundQuickClean).not.toHaveBeenCalled();
    click("Limpiar ahora");
    expect(api.backgroundQuickClean).toHaveBeenCalledTimes(1);
  });

  it("cleans nothing when it is cancelled", () => {
    const { onDone } = show({ kind: "quick_clean", bytes: 1 });
    click("Cancelar");
    expect(onDone).toHaveBeenCalledTimes(1);
    expect(api.backgroundQuickClean).not.toHaveBeenCalled();
  });
});

describe("useBackgroundRequests", () => {
  it("takes what the window was opened for and what arrives later", async () => {
    const request = (r: Partial<BackgroundRequest>) =>
      vi.mocked(api.backgroundTakeRequest).mockResolvedValueOnce({
        page: null,
        prompt: null,
        ...r,
      });
    const onPage = vi.fn();
    const onSettings = vi.fn();
    request({ page: "dev_cleaner" });
    const { result, unmount } = renderHook(() => useBackgroundRequests(onPage, onSettings));
    await act(async () => {
      await vi.waitFor(() => expect(onPage).toHaveBeenCalledWith("dev_cleaner"));
    });
    expect(result.current.prompt).toBeNull();

    request({ prompt: { kind: "close" } });
    await act(async () => handlers.get("background-request")?.({ payload: null }));
    expect(result.current.prompt).toEqual({ kind: "close" });

    const saved = { ...DEFAULT_SETTINGS, closeAction: "tray" };
    act(() => handlers.get("settings-changed")?.({ payload: saved }));
    expect(onSettings).toHaveBeenCalledWith(saved);

    unmount();
    expect(handlers.size).toBe(0);
  });
});
