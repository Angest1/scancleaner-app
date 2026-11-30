// @vitest-environment jsdom
import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useThrottledValue } from "./useThrottledValue";

const render = () => renderHook(({ v }) => useThrottledValue(v, 2000), { initialProps: { v: 0 } });
const wait = (ms: number) => act(() => void vi.advanceTimersByTime(ms));

describe("useThrottledValue", () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  it("lets the first change through, holds a burst and ends on the last value", () => {
    const { result, rerender } = render();
    wait(3000);
    rerender({ v: 1 });
    expect(result.current).toBe(1);
    for (const v of [2, 3, 4]) {
      wait(250);
      rerender({ v });
      expect(result.current).toBe(1);
    }
    wait(2000);
    expect(result.current).toBe(4);
  });

  it("keeps updating under constant changes", () => {
    const { result, rerender } = render();
    for (let v = 1; v <= 40; v++) {
      rerender({ v });
      wait(250);
    }
    expect(result.current).toBeGreaterThan(30);
  });
});
