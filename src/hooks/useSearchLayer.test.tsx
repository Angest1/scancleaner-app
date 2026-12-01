// @vitest-environment jsdom
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { isSearchShortcut, useSearchLayer } from "./useSearchLayer";

const press = (init: KeyboardEventInit) => {
  const e = new KeyboardEvent("keydown", { cancelable: true, bubbles: true, ...init });
  act(() => void window.dispatchEvent(e));
  return e;
};

describe("isSearchShortcut", () => {
  it("is Ctrl+F or Cmd+F and nothing more", () => {
    expect(isSearchShortcut(new KeyboardEvent("keydown", { key: "f", ctrlKey: true }))).toBe(true);
    expect(isSearchShortcut(new KeyboardEvent("keydown", { key: "F", ctrlKey: true }))).toBe(true);
    expect(isSearchShortcut(new KeyboardEvent("keydown", { key: "f", metaKey: true }))).toBe(true);
    expect(isSearchShortcut(new KeyboardEvent("keydown", { key: "f" }))).toBe(false);
    expect(
      isSearchShortcut(new KeyboardEvent("keydown", { key: "f", ctrlKey: true, shiftKey: true })),
    ).toBe(false);
    expect(isSearchShortcut(new KeyboardEvent("keydown", { key: "g", ctrlKey: true }))).toBe(false);
  });
});

describe("useSearchLayer", () => {
  it("opens with Ctrl+F, keeps the page's own find box away and asks for the focus again", () => {
    const { result } = renderHook(() => useSearchLayer(true));
    expect(result.current.open).toBe(false);
    const e = press({ key: "f", ctrlKey: true });
    expect(e.defaultPrevented).toBe(true);
    expect(result.current.open).toBe(true);
    const first = result.current.focusSignal;
    press({ key: "f", ctrlKey: true });
    expect(result.current.focusSignal).toBeGreaterThan(first);
    act(() => result.current.closeSearch());
    expect(result.current.open).toBe(false);
  });

  it("does not open on top of another dialog, but still works from inside the search", () => {
    const { result } = renderHook(() => useSearchLayer(true));
    const other = document.body.appendChild(document.createElement("dialog"));
    other.setAttribute("aria-modal", "true");
    const e = press({ key: "f", ctrlKey: true });
    expect(e.defaultPrevented).toBe(false);
    expect(result.current.open).toBe(false);
    other.remove();

    const own = document.body.appendChild(document.createElement("dialog"));
    own.setAttribute("aria-modal", "true");
    own.innerHTML = '<input role="searchbox" />';
    expect(press({ key: "f", ctrlKey: true }).defaultPrevented).toBe(true);
    expect(result.current.open).toBe(true);
    own.remove();
  });

  it("does nothing while the app is not ready", () => {
    const { result } = renderHook(() => useSearchLayer(false));
    const e = press({ key: "f", ctrlKey: true });
    expect(e.defaultPrevented).toBe(false);
    expect(result.current.open).toBe(false);
  });
});
