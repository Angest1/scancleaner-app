import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_SETTINGS } from "../lib/appSettings";
import type { IndexingServiceStatus } from "../lib/ipcTypes";
import { SettingsView } from "./SettingsView";

const api = vi.hoisted(() => ({
  saveAppSettings: vi.fn(),
  getLanguage: vi.fn(),
  serviceStatus: vi.fn(),
  serviceInstall: vi.fn(),
  serviceUninstall: vi.fn(),
  autostartStatus: () => Promise.resolve(null),
}));

vi.mock("../lib/ipc", () => ({ api }));
vi.mock("../components/scheduled/ScheduledCleanSection", () => ({
  ScheduledCleanSection: () => null,
}));

const running: IndexingServiceStatus = {
  installed: true,
  running: true,
  pipeReachable: true,
  outdated: false,
  pipeName: "\\\\.\\pipe\\ScanCleanerIndexSvc_v4",
  binaryPath: "C:\\Program Files\\ScanCleaner Index Service\\svc.exe",
};

async function show(status: IndexingServiceStatus) {
  api.serviceStatus.mockResolvedValue(status);
  render(
    <SettingsView
      settings={DEFAULT_SETTINGS}
      serviceStatus={status}
      drives={[]}
      onSettingsChange={() => {}}
      onServiceStatusChange={() => {}}
      onRescanAll={() => {}}
    />,
  );
  await act(async () => {});
}

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("indexing service of an older version", () => {
  it("says it is not used, offers to reinstall it and still lets the user remove it", async () => {
    await show({ ...running, pipeReachable: false, outdated: true });

    expect(screen.getByText("Versión antigua")).toBeTruthy();
    expect(screen.queryByText("Activo")).toBeNull();
    expect(screen.getByRole("alert").textContent).toContain("no lo usa");
    expect(screen.getByRole("button", { name: /Desinstalar servicio/ })).toBeTruthy();

    api.serviceInstall.mockResolvedValue(running);
    fireEvent.click(screen.getByRole("button", { name: /Reinstalar servicio/ }));
    await act(async () => {});
    expect(api.serviceInstall).toHaveBeenCalledTimes(1);
  });

  it("shows nothing of that for a service that answers", async () => {
    await show(running);
    expect(screen.getByText("Activo")).toBeTruthy();
    expect(screen.queryByText("Versión antigua")).toBeNull();
    expect(screen.queryByRole("button", { name: /Reinstalar servicio/ })).toBeNull();
    // The pipe the page names is the one the engine reports, not a stale copy.
    expect(screen.getByText(/ScanCleanerIndexSvc_v4/)).toBeTruthy();
  });
});
