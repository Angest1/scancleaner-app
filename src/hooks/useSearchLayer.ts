import { useCallback, useEffect, useState } from "react";

/** Is it `Ctrl+F` (or `Cmd+F`) and nothing else? */
export function isSearchShortcut(e: KeyboardEvent): boolean {
  return (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "f";
}

/** A dialog that is not the search is on screen: a confirmation, the cleanup preview... */
function anotherDialogIsOpen(): boolean {
  return [...document.querySelectorAll('dialog[aria-modal="true"]')].some(
    (d) => !d.querySelector('[role="searchbox"]'),
  );
}

/**
 * Whether the global search is open. `Ctrl+F` opens it (and, if it is open already, asks for the
 * focus again) wherever the user is, and the page's own find box does not appear. It does not
 * open on top of another dialog: what the user is answering there comes first.
 */
export function useSearchLayer(available: boolean) {
  const [open, setOpen] = useState(false);
  const [focusSignal, setFocusSignal] = useState(0);

  const openSearch = useCallback(() => {
    setOpen(true);
    setFocusSignal((n) => n + 1);
  }, []);
  const closeSearch = useCallback(() => setOpen(false), []);

  useEffect(() => {
    if (!available) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (!isSearchShortcut(e) || anotherDialogIsOpen()) return;
      e.preventDefault();
      openSearch();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [available, openSearch]);

  return { open, focusSignal, openSearch, closeSearch };
}
