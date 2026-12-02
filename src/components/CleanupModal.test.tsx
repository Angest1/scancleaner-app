// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { CleanupPlan } from "../lib/ipc";
import { CleanupModal } from "./CleanupModal";

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));

afterEach(cleanup);

const plan: CleanupPlan = {
  planId: "p",
  mode: "recycle_bin",
  items: [{ path: String.raw`C:\dead`, category: "broken_link", bytes: 0 }],
  blockedItems: [],
  totalBytes: 0,
  warnings: [],
};

function show(confirmText?: string) {
  const onExecute = vi.fn();
  render(
    <CleanupModal
      plan={plan}
      executing={false}
      result={null}
      onChangeMode={vi.fn()}
      onExecute={onExecute}
      onClose={vi.fn()}
      confirmText={confirmText}
    />,
  );
  return { onExecute, run: screen.getByRole("button", { name: /Confirmar y ejecutar limpieza/ }) };
}

describe("CleanupModal", () => {
  it("with a confirmation text, asks for it even out of the permanent mode", () => {
    const { onExecute, run } = show("Confirmo que los enlaces rotos se eliminan.");
    expect((run as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(screen.getByRole("checkbox", { name: /enlaces rotos se eliminan/ }));
    expect((run as HTMLButtonElement).disabled).toBe(false);
    fireEvent.click(run);
    expect(onExecute).toHaveBeenCalledWith(true);
  });

  it("without one, the Recycle Bin mode needs no confirmation", () => {
    const { onExecute, run } = show();
    expect(screen.queryByRole("checkbox")).toBeNull();
    fireEvent.click(run);
    expect(onExecute).toHaveBeenCalledWith(false);
  });
});
