// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_SETTINGS } from "../../lib/appSettings";
import { type AppSettings, type DriveInfo, api } from "../../lib/ipc";
import { SettingsView } from "../../pages/SettingsView";
import { BackgroundSection } from "./BackgroundSection";

vi.mock("../scheduled/ScheduledCleanSection", () => ({ ScheduledCleanSection: () => null }));
vi.mock("../../lib/ipc", () => ({
  api: {
    autostartStatus: vi.fn(),
    openStartupApps: vi.fn().mockResolvedValue(undefined),
    saveAppSettings: vi.fn(),
    serviceStatus: vi.fn().mockResolvedValue(null),
  },
}));

const drive = (rootPath: string, kind = "fixed"): DriveInfo =>
  ({ rootPath, kind, label: "", available: true }) as DriveInfo;

function show(patch: Partial<AppSettings> = {}, drives: DriveInfo[] = [drive("C:\\")]) {
  const onUpdate = vi.fn();
  const settings = { ...DEFAULT_SETTINGS, ...patch };
  render(
    <BackgroundSection settings={settings} saving={false} drives={drives} onUpdate={onUpdate} />,
  );
  return onUpdate;
}

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(api.autostartStatus).mockResolvedValue({ registered: true, disabledByUser: false });
});
afterEach(cleanup);

describe("Segundo plano", () => {
  it("shows the defaults and saves each option", () => {
    const onUpdate = show();
    expect(
      screen.getByText("Las limpiezas programadas se ejecutan aunque ScanCleaner esté cerrada."),
    ).toBeTruthy();

    const close = screen.getByLabelText<HTMLSelectElement>("Al cerrar la ventana");
    expect(close.value).toBe("ask");
    fireEvent.change(close, { target: { value: "tray" } });
    expect(onUpdate).toHaveBeenLastCalledWith({ closeAction: "tray" });

    for (const [name, before, patch] of [
      [/Minimizar a la bandeja en vez/, false, { minimizeToTray: true }],
      [/Iniciar con Windows/, false, { startWithWindowsTray: true }],
      [/Mantener el índice actualizado/, true, { keepIndexInBackground: false }],
    ] as const) {
      const box = screen.getByRole<HTMLInputElement>("checkbox", { name });
      expect(box.checked).toBe(before);
      fireEvent.click(box);
      expect(onUpdate).toHaveBeenLastCalledWith(patch);
    }
  });

  it("says that the Task Manager disabled the start, without offering to undo it", async () => {
    vi.mocked(api.autostartStatus).mockResolvedValue({ registered: true, disabledByUser: true });
    const onUpdate = show({ startWithWindowsTray: true });
    await screen.findByText(/desactivado en el Administrador de tareas/);
    fireEvent.click(screen.getByRole("button", { name: /Abrir aplicaciones de inicio/ }));
    expect(api.openStartupApps).toHaveBeenCalledTimes(1);
    expect(onUpdate).not.toHaveBeenCalled();
  });

  it("does not look at the start with Windows while it is off", () => {
    show();
    expect(api.autostartStatus).not.toHaveBeenCalled();
  });

  it("saves a limit when the field is left, and drops an invalid one", () => {
    const onUpdate = show();
    const percent = within(
      screen.getByRole("group", { name: "Límite general" }),
    ).getByLabelText<HTMLInputElement>(/^Menos de/);
    expect(percent.value).toBe("10");

    fireEvent.change(percent, { target: { value: "15" } });
    expect(onUpdate).not.toHaveBeenCalled();
    fireEvent.blur(percent);
    expect(onUpdate).toHaveBeenLastCalledWith({
      lowSpace: { general: { enabled: true, percent: 15, gb: 20 }, drives: {} },
    });

    onUpdate.mockClear();
    for (const bad of ["", "95", "0"]) {
      fireEvent.change(percent, { target: { value: bad } });
      fireEvent.blur(percent);
    }
    expect(onUpdate).not.toHaveBeenCalled();
    expect(percent.value).toBe("10");
  });

  it("gives its own limit to a fixed drive only", () => {
    const onUpdate = show({}, [drive("C:\\"), drive("D:\\"), drive("X:\\", "network")]);
    expect(screen.queryByRole("checkbox", { name: /Límite propio para X:/ })).toBeNull();
    fireEvent.click(screen.getByRole("checkbox", { name: /Límite propio para D:/ }));
    expect(onUpdate).toHaveBeenLastCalledWith({
      lowSpace: {
        ...DEFAULT_SETTINGS.lowSpace,
        drives: { "D:\\": { enabled: true, percent: 10, gb: 20 } },
      },
    });
  });

  it("hides the limits when the alerts are off", () => {
    show({
      lowSpace: { general: { enabled: false, percent: 10, gb: 20 }, drives: {} },
    });
    expect(screen.queryByRole("group", { name: "Límite general" })).toBeNull();
  });
});

describe("SettingsView", () => {
  function Host() {
    const [settings, setSettings] = useState(DEFAULT_SETTINGS);
    return (
      <SettingsView
        settings={settings}
        serviceStatus={null}
        drives={[]}
        onSettingsChange={setSettings}
        onServiceStatusChange={() => {}}
        onRescanAll={() => {}}
      />
    );
  }

  it("keeps both of two changes in a row, whatever the first answer does", async () => {
    const answers: (() => void)[] = [];
    vi.mocked(api.saveAppSettings).mockImplementation(
      (s) => new Promise((resolve) => answers.push(() => resolve(s))),
    );
    render(<Host />);
    fireEvent.click(screen.getByRole("checkbox", { name: /Minimizar a la bandeja en vez/ }));
    fireEvent.change(screen.getByLabelText("Al cerrar la ventana"), { target: { value: "exit" } });

    expect(api.saveAppSettings).toHaveBeenLastCalledWith({
      ...DEFAULT_SETTINGS,
      minimizeToTray: true,
      closeAction: "exit",
    });
    for (const answer of answers) answer();
    await screen.findByText("Preferencias guardadas.");
    expect(screen.getByLabelText<HTMLSelectElement>("Al cerrar la ventana").value).toBe("exit");
  });

  it("goes back to the stored value when saving fails", async () => {
    vi.mocked(api.saveAppSettings).mockRejectedValue("No se pudo guardar");
    render(<Host />);
    const box = screen.getByRole<HTMLInputElement>("checkbox", { name: /Iniciar con Windows/ });
    fireEvent.click(box);
    await screen.findByText("No se pudo guardar");
    await waitFor(() => expect(box.checked).toBe(false));
  });
});
