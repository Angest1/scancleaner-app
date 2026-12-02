// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { QuickLookProvider, previewRow } from "../../hooks/useQuickLook";
import type { FilePreview } from "../../lib/ipcPreview";
import { QuickLookPanel } from "./QuickLookPanel";

const file = vi.fn();
const openDefault = vi.fn();
vi.mock("../../lib/ipcPreview", () => ({
  previewApi: {
    file: (path: string, id: number, session: string) => file(path, id, session),
    openDefault: (path: string) => openDefault(path),
  },
}));
vi.mock("../../lib/ipc", () => ({ api: { openInExplorer: vi.fn(async () => undefined) } }));

const PATHS = ["C:\\a.txt", "C:\\b.txt", "C:\\c.txt"];

function preview(path: string, over: Partial<FilePreview> = {}): FilePreview {
  return {
    path,
    name: path.slice(3),
    kind: "text",
    size: 5,
    allocated: 4096,
    created: null,
    modified: null,
    accessed: null,
    text: `<b>${path}</b>`,
    truncated: false,
    encoding: "UTF-8",
    image: null,
    width: null,
    height: null,
    media: null,
    thumbnail: null,
    note: null,
    canOpen: true,
    ...over,
  };
}

function Harness() {
  return (
    <QuickLookProvider>
      <ul>
        {PATHS.map((p) => (
          <li key={p} data-testid={p} {...previewRow(p)}>
            <input type="checkbox" aria-label={`pick ${p}`} />
            {p}
          </li>
        ))}
      </ul>
      <QuickLookPanel />
    </QuickLookProvider>
  );
}

function ModalHarness({ optIn, confirm }: { optIn: boolean; confirm?: boolean }) {
  return (
    <QuickLookProvider>
      <dialog open aria-modal="true" data-testid="search">
        <ul>
          {PATHS.map((p) => (
            <li key={p} data-testid={p} {...previewRow(p, optIn)}>
              {p}
            </li>
          ))}
        </ul>
      </dialog>
      {confirm && <dialog open aria-modal="true" aria-label="confirm" />}
      <QuickLookPanel />
    </QuickLookProvider>
  );
}

beforeEach(() => {
  openDefault.mockResolvedValue(undefined);
  // jsdom does not scroll.
  Element.prototype.scrollIntoView = vi.fn();
  file.mockImplementation(async (path: string) => preview(path));
});
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("quick look", () => {
  it("opens with Space on a row, shows the text as text, and Esc closes it", async () => {
    render(<Harness />);
    const row = screen.getByTestId("C:\\a.txt");
    row.focus();
    fireEvent.keyDown(row, { key: " " });
    expect(await screen.findByRole("dialog")).toBeTruthy();
    // Markup in a file is shown as characters, never as elements.
    expect((await screen.findByText("<b>C:\\a.txt</b>")).tagName).toBe("PRE");
    expect(document.querySelector("dialog b")).toBeNull();
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(document.activeElement).toBe(row);
  });

  it("does not open from a checkbox, where Space marks the box", () => {
    render(<Harness />);
    const box = screen.getByLabelText("pick C:\\a.txt");
    box.focus();
    fireEvent.keyDown(box, { key: " " });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(file).not.toHaveBeenCalled();
  });

  it("changes file with the arrows and drops the answer of the one left behind", async () => {
    let late: (p: FilePreview) => void = () => undefined;
    file.mockImplementationOnce(
      () =>
        new Promise<FilePreview>((r) => {
          late = r;
        }),
    );
    render(<Harness />);
    const row = screen.getByTestId("C:\\a.txt");
    row.focus();
    fireEvent.keyDown(row, { key: " " });
    await waitFor(() => expect(file).toHaveBeenCalledTimes(1));
    fireEvent.keyDown(window, { key: "ArrowDown" });
    expect(await screen.findByText("<b>C:\\b.txt</b>")).toBeTruthy();
    late(preview("C:\\a.txt"));
    await Promise.resolve();
    expect(screen.queryByText("<b>C:\\a.txt</b>")).toBeNull();
    fireEvent.keyDown(window, { key: "ArrowDown" });
    expect(await screen.findByText("<b>C:\\c.txt</b>")).toBeTruthy();
    fireEvent.keyDown(window, { key: "ArrowUp" });
    expect(await screen.findByText("<b>C:\\b.txt</b>")).toBeTruthy();
  });

  it("says a cloud file is in the cloud and does not offer to open it", async () => {
    file.mockImplementation(async (path: string) =>
      preview(path, { kind: "cloud", text: null, canOpen: false }),
    );
    render(<Harness />);
    const row = screen.getByTestId("C:\\a.txt");
    row.focus();
    fireEvent.keyDown(row, { key: " " });
    expect(await screen.findByText("Archivo en la nube")).toBeTruthy();
    const open = screen.getByRole("button", { name: /Abrir con la app predeterminada/ });
    expect((open as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(open);
    expect(openDefault).not.toHaveBeenCalled();
  });

  it("shows the first page of a PDF the engine drew, and the thumbnail when it could not", async () => {
    const page = "data:image/png;base64,iVBORw0KGgo=";
    file.mockImplementation(async (path: string) =>
      preview(path, {
        kind: "pdf",
        text: null,
        image: path === PATHS[0] ? page : null,
        thumbnail: path === PATHS[0] ? null : "data:image/bmp;base64,Qk0=",
      }),
    );
    render(<Harness />);
    const row = screen.getByTestId(PATHS[0]);
    row.focus();
    fireEvent.keyDown(row, { key: " " });
    const img = (await screen.findByAltText("Primera página de a.txt")) as HTMLImageElement;
    expect(img.src).toBe(page);
    expect(screen.queryByText(/No se pudo dibujar la primera página/)).toBeNull();
    fireEvent.keyDown(window, { key: "ArrowDown" });
    expect(await screen.findByText(/No se pudo dibujar la primera página/)).toBeTruthy();
  });

  it("shows a clear error for a locked file", async () => {
    file.mockRejectedValue("Another program has the file locked");
    render(<Harness />);
    const row = screen.getByTestId("C:\\a.txt");
    row.focus();
    fireEvent.keyDown(row, { key: " " });
    expect(await screen.findByText(/has the file locked/)).toBeTruthy();
  });

  it("opens with the default app only on an explicit click", async () => {
    render(<Harness />);
    const row = screen.getByTestId("C:\\b.txt");
    row.focus();
    fireEvent.keyDown(row, { key: " " });
    await screen.findByText("<b>C:\\b.txt</b>");
    expect(openDefault).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: /Abrir con la app predeterminada/ }));
    expect(openDefault).toHaveBeenCalledWith("C:\\b.txt");
  });

  it("asks with the id of this window, the same for every request", async () => {
    render(<Harness />);
    const row = screen.getByTestId(PATHS[0]);
    row.focus();
    fireEvent.keyDown(row, { key: " " });
    await screen.findByText(`<b>${PATHS[0]}</b>`);
    fireEvent.keyDown(window, { key: "ArrowDown" });
    await screen.findByText(`<b>${PATHS[1]}</b>`);
    const sessions = file.mock.calls.map((c) => c[2]);
    expect(sessions).toHaveLength(2);
    expect(typeof sessions[0]).toBe("string");
    expect(sessions[0].length).toBeGreaterThan(8);
    expect(sessions[1]).toBe(sessions[0]);
  });

  it("opens from a list inside the search dialog and Esc closes only the preview", async () => {
    const onEscape = vi.fn();
    const watch = (e: KeyboardEvent) => e.key === "Escape" && onEscape();
    window.addEventListener("keydown", watch);
    render(<ModalHarness optIn />);
    const row = screen.getByTestId(PATHS[1]);
    row.focus();
    fireEvent.keyDown(row, { key: " " });
    expect(await screen.findByText(`<b>${PATHS[1]}</b>`)).toBeTruthy();
    fireEvent.keyDown(document.activeElement ?? window, { key: "Escape" });
    await waitFor(() => expect(screen.queryByText(`<b>${PATHS[1]}</b>`)).toBeNull());
    expect(onEscape).not.toHaveBeenCalled();
    expect(screen.getByTestId("search")).toBeTruthy();
    expect(document.activeElement).toBe(row);
    window.removeEventListener("keydown", watch);
  });

  it("never opens from a row that did not opt in, nor under another dialog", () => {
    const { unmount } = render(<ModalHarness optIn={false} />);
    const a = screen.getByTestId(PATHS[0]);
    a.focus();
    fireEvent.keyDown(a, { key: " " });
    expect(file).not.toHaveBeenCalled();
    unmount();
    render(<ModalHarness optIn confirm />);
    const b = screen.getByTestId(PATHS[0]);
    b.focus();
    fireEvent.keyDown(b, { key: " " });
    expect(file).not.toHaveBeenCalled();
  });
});
