import { describe, expect, it } from "vitest";

/** Project rule: no file in `src/` goes over 400 lines. */
const LIMIT = 400;

const sources = import.meta.glob<string>("/src/**/*.{ts,tsx}", {
  query: "?raw",
  import: "default",
  eager: true,
});

describe("source files", () => {
  it(`stay at ${LIMIT} lines or fewer`, () => {
    const all = Object.entries(sources);
    expect(all.length).toBeGreaterThan(100);
    const over = all
      .map(([path, text]) => ({ path, lines: text.split("\n").length - 1 }))
      .filter((f) => f.lines > LIMIT);
    expect(over).toEqual([]);
  });
});
