import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_SETTINGS } from "../../lib/appSettings";
import { setLanguage } from "../../lib/i18n";
import type { AppSettings } from "../../lib/ipc";
import { SettingsView } from "../../pages/SettingsView";

const api = vi.hoisted(() => ({
  saveAppSettings: vi.fn(),
  getLanguage: vi.fn(),
  serviceStatus: () => Promise.reject(new Error("not available")),
  autostartStatus: () => Promise.resolve(null),
}));

vi.mock("../../lib/ipc", () => ({ api }));
vi.mock("../scheduled/ScheduledCleanSection", () => ({ ScheduledCleanSection: () => null }));

function Page() {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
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

afterEach(async () => {
  cleanup();
  vi.clearAllMocks();
  await act(() => setLanguage("es"));
});

describe("language selector", () => {
  it("saves the choice and shows the page in the language the engine answers", async () => {
    api.saveAppSettings.mockImplementation((s: AppSettings) => Promise.resolve(s));
    api.getLanguage.mockResolvedValue("en");
    render(<Page />);

    const select = screen.getByLabelText<HTMLSelectElement>("Idioma");
    expect([...select.options].map((o) => o.text)).toEqual([
      "Idioma del sistema",
      "English",
      "Español",
    ]);
    expect(select.value).toBe("system");

    fireEvent.change(select, { target: { value: "en" } });

    await waitFor(() => expect(screen.getByLabelText("Language")).toBeTruthy());
    expect(api.saveAppSettings.mock.calls[0][0]).toMatchObject({ language: "en" });
    expect(screen.queryByText("Idioma")).toBeNull();
    expect(screen.getByText("System language")).toBeTruthy();
  });

  it("stays in the same language if the choice cannot be saved", async () => {
    api.saveAppSettings.mockRejectedValue("[[errors.unknown]]");
    render(<Page />);
    fireEvent.change(screen.getByLabelText("Idioma"), { target: { value: "en" } });
    await waitFor(() => expect(screen.getByRole("alert")).toBeTruthy());
    expect(screen.getByLabelText<HTMLSelectElement>("Idioma").value).toBe("system");
    expect(api.getLanguage).not.toHaveBeenCalled();
  });
});
