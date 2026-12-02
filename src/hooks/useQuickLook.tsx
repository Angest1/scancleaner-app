import {
  type ReactNode,
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import { type FilePreview, previewApi } from "../lib/ipcPreview";
import { tx } from "../lib/messages";

/**
 * Props that make a row of a list previewable: Space on the focused row opens the quick look.
 * Space on a checkbox or a button keeps doing what it did.
 */
export function previewRow(path: string, inModal = false) {
  return {
    "data-preview-path": path,
    // Only a list that lives in a dialog of its own (the search) says so; a confirmation never does.
    "data-preview-modal": inModal ? "" : undefined,
    tabIndex: 0,
  } as const;
}

/** One per load of the window: the engine tells a new window from the old one by it. */
const SESSION =
  globalThis.crypto?.randomUUID?.() ??
  `${Date.now().toString(36)}${Math.random().toString(36).slice(2)}`;

const ROW = "[data-preview-path]";
/** A key that belongs to a control, or to a dialog that is already open, is never taken. */
const OWN_KEYS =
  'input, button, select, textarea, a, summary, [contenteditable], [role="button"], [role="checkbox"]';

function rowOf(target: EventTarget | null): HTMLElement | null {
  if (!(target instanceof HTMLElement)) return null;
  const row = target.closest<HTMLElement>(ROW);
  if (!row || row !== target) return null;
  return row.closest(OWN_KEYS) ? null : row;
}

/** The previewable rows that share a list with `from`, in the order they are painted. */
function siblings(from: HTMLElement): HTMLElement[] {
  let box: HTMLElement | null = from.parentElement;
  while (box && box.querySelectorAll(ROW).length < 2 && box !== document.body) {
    box = box.parentElement;
  }
  return Array.from((box ?? document.body).querySelectorAll<HTMLElement>(ROW));
}

/** The row of `path` inside the place the quick look was opened from, not anywhere on the page. */
function findRow(path: string, root: ParentNode): HTMLElement | null {
  for (const el of root.querySelectorAll<HTMLElement>(ROW)) {
    if (el.dataset.previewPath === path) return el;
  }
  return null;
}

export interface QuickLook {
  path: string | null;
  data: FilePreview | null;
  error: string | null;
  loading: boolean;
  position: { index: number; count: number } | null;
  close: () => void;
  step: (by: 1 | -1) => void;
  openDefault: () => void;
}

function useQuickLookState(): QuickLook {
  const [path, setPath] = useState<string | null>(null);
  const [data, setData] = useState<FilePreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [position, setPosition] = useState<QuickLook["position"]>(null);
  const requests = useRef(0);
  const opener = useRef<HTMLElement | null>(null);
  const scope = useRef<ParentNode>(document);

  const show = useCallback((row: HTMLElement) => {
    const next = row.dataset.previewPath;
    if (!next) return;
    const list = siblings(row);
    setPosition({ index: list.indexOf(row) + 1, count: list.length });
    setPath(next);
  }, []);

  // Only the answer to the newest request is kept: a file chosen since drops the older one.
  useEffect(() => {
    if (!path) return;
    const id = ++requests.current;
    setData(null);
    setError(null);
    previewApi
      .file(path, id, SESSION)
      .then((preview) => {
        if (id === requests.current) setData(preview);
      })
      .catch((e) => {
        if (id === requests.current && !String(e).includes("errors.preview.superseded")) {
          setError(tx(e));
        }
      });
    return () => {
      requests.current += 1;
    };
  }, [path]);

  const close = useCallback(() => {
    requests.current += 1;
    const back = path ? findRow(path, scope.current) : null;
    setPath(null);
    setData(null);
    setError(null);
    setPosition(null);
    const target = back ?? opener.current;
    opener.current = null;
    if (target?.isConnected) target.focus({ preventScroll: true });
  }, [path]);

  const step = useCallback(
    (by: 1 | -1) => {
      const row = path ? findRow(path, scope.current) : null;
      if (!row) return;
      const list = siblings(row);
      const next = list[list.indexOf(row) + by];
      if (next) {
        next.scrollIntoView({ block: "nearest" });
        show(next);
      } else {
        // At the end of what is painted: the list scrolls so the next press finds more.
        row.scrollIntoView({ block: "nearest" });
      }
    },
    [path, show],
  );

  const openDefault = useCallback(() => {
    if (!path) return;
    previewApi.openDefault(path).catch((e) => setError(tx(e)));
  }, [path]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return;
      if (!path) {
        if (e.key !== " " || e.repeat || e.defaultPrevented) return;
        const row = rowOf(e.target);
        if (!row) return;
        // Under a dialog only a list that opted in, inside the dialog on top, is taken.
        const dialogs = document.querySelectorAll("dialog[open], [aria-modal='true']");
        const top = dialogs[dialogs.length - 1];
        if (top && !(row.hasAttribute("data-preview-modal") && top.contains(row))) return;
        scope.current = row.closest("dialog") ?? document;
        e.preventDefault();
        opener.current = row;
        show(row);
        return;
      }
      const own = e.target instanceof HTMLElement && e.target.closest("button, a, input");
      if (e.key === "Escape" || (e.key === " " && !own)) {
        e.preventDefault();
        e.stopPropagation();
        if (!e.repeat) close();
      } else if (e.key === "ArrowDown" || e.key === "ArrowRight") {
        e.preventDefault();
        e.stopPropagation();
        step(1);
      } else if (e.key === "ArrowUp" || e.key === "ArrowLeft") {
        e.preventDefault();
        e.stopPropagation();
        step(-1);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [path, show, close, step]);

  return {
    path,
    data,
    error,
    loading: path !== null && !data && !error,
    position,
    close,
    step,
    openDefault,
  };
}

const Context = createContext<QuickLook | null>(null);

/** Around the app: Space on a focused row of any list that carries `previewRow` opens the panel. */
export function QuickLookProvider({ children }: { children: ReactNode }) {
  const value = useQuickLookState();
  return <Context.Provider value={value}>{children}</Context.Provider>;
}

export function useQuickLook() {
  const value = useContext(Context);
  if (!value) throw new Error("QuickLookProvider is missing");
  return value;
}
