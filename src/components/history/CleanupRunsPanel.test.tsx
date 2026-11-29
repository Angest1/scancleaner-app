// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { CleanupRun } from "../../lib/ipcScheduledTypes";
import { CleanupRunsPanel } from "./CleanupRunsPanel";

const run = (patch: Partial<CleanupRun>): CleanupRun => ({
  runId: "r1",
  date: "2026-03-01T12:00:00Z",
  origen: "programado",
  profileName: "Mantenimiento semanal",
  elevated: false,
  outcome: "parcial",
  reason: "1 elementos no se pudieron limpiar.",
  estimatedBytes: 4096,
  freedBytes: 2048,
  realFreedBytes: 1024,
  reviewBytes: 8192,
  items: 4,
  errors: ["C:\\x: acceso denegado"],
  categories: [{ categoria: "Sistema", bytes: 2048 }],
  skippedRules: [{ nombre: "Docker", motivo: "Docker no está corriendo; no se inicia." }],
  ...patch,
});

afterEach(cleanup);

describe("CleanupRunsPanel", () => {
  it("opens the run a notification pointed to and leads to the items to review", () => {
    const onReview = vi.fn();
    render(
      <CleanupRunsPanel runs={[run({})]} loading={false} openRunId="r1" onReview={onReview} />,
    );
    expect(screen.getByText("C:\\x: acceso denegado")).toBeTruthy();
    expect(screen.getByText(/Docker no está corriendo/)).toBeTruthy();
    fireEvent.click(screen.getByText("Revisar en Limpieza Dev"));
    expect(onReview).toHaveBeenCalledTimes(1);
  });

  it("filters by origin", () => {
    const manual = run({ runId: "m", origen: "manual", profileName: null });
    render(
      <CleanupRunsPanel
        runs={[run({}), manual]}
        loading={false}
        openRunId={null}
        onReview={() => {}}
      />,
    );
    fireEvent.click(screen.getByRole("tab", { name: "Manuales" }));
    expect(screen.queryByText(/Mantenimiento semanal/)).toBeNull();
    expect(screen.getByText("Manual")).toBeTruthy();
  });
});
