// @vitest-environment jsdom
import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useEntrance } from "./useEntrance";

const render = () =>
  renderHook(({ ready, key }) => useEntrance(ready, key), {
    initialProps: { ready: false, key: "all" },
  });
const settle = () => act(() => vi.advanceTimersByTime(1000));

describe("useEntrance", () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  it("waits for the content, animates it once and stops", () => {
    const { result, rerender } = render();
    settle();
    expect(result.current).toBe("");
    rerender({ ready: true, key: "all" });
    expect(result.current).toBe("sc-rows-enter");
    settle();
    expect(result.current).toBe("");
  });

  it("does not animate again when a search empties the list and brings it back", () => {
    const { result, rerender } = render();
    rerender({ ready: true, key: "all" });
    settle();
    rerender({ ready: false, key: "all" });
    rerender({ ready: true, key: "all" });
    expect(result.current).toBe("");
  });

  it("animates again when the category changes", () => {
    const { result, rerender } = render();
    rerender({ ready: true, key: "all" });
    settle();
    rerender({ ready: true, key: "temp" });
    expect(result.current).toBe("sc-rows-enter");
  });
});
