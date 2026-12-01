import { describe, expect, it } from "vitest";
import {
  activeFilterCount,
  bytesToField,
  dayEnd,
  dayStart,
  dropNested,
  emptyQuery,
  isQueryEmpty,
  normalizeQuery,
  parseSizeBytes,
  splitList,
  toDay,
} from "./searchModel";

describe("searchModel", () => {
  describe("what counts as a search", () => {
    it("an empty query has nothing to run, and a name alone is enough", () => {
      const q = emptyQuery();
      expect(isQueryEmpty(q)).toBe(true);
      expect(isQueryEmpty({ ...q, name: { text: "   ", mode: "contains" } })).toBe(true);
      expect(isQueryEmpty({ ...q, name: { text: "log", mode: "contains" } })).toBe(false);
    });

    it("any filter is enough, but the drive alone is not", () => {
      const q = emptyQuery();
      expect(isQueryEmpty({ ...q, driveRoot: "C:\\" })).toBe(true);
      expect(isQueryEmpty({ ...q, kind: "folder" })).toBe(false);
      expect(isQueryEmpty({ ...q, cloud: false })).toBe(false);
      expect(
        isQueryEmpty({
          ...q,
          modified: { ...q.modified, olderThan: { amount: 1, unit: "years" } },
        }),
      ).toBe(false);
    });

    it("counts the filters in use but not the name", () => {
      const q = emptyQuery();
      expect(activeFilterCount(q)).toBe(0);
      const busy = {
        ...q,
        name: { text: "x", mode: "contains" as const },
        extensions: ["log"],
        minBytes: 10,
        kind: "file" as const,
        driveRoot: "C:\\",
        modified: { ...q.modified, within: { amount: 24, unit: "hours" as const } },
      };
      expect(activeFilterCount(busy)).toBe(5);
    });
  });

  describe("normalizeQuery", () => {
    it("fills what an older saved search does not have", () => {
      const q = normalizeQuery({ name: { text: "a" } } as never);
      expect(q.name).toEqual({ text: "a", mode: "contains" });
      expect(q.modified.within).toBeNull();
      expect(q.sort).toEqual({ key: "size", descending: true });
      expect(normalizeQuery(null)).toEqual(emptyQuery());
    });
  });

  describe("sizes", () => {
    it("reads a number with a unit and refuses what is not one", () => {
      expect(parseSizeBytes("1", "KB")).toBe(1024);
      expect(parseSizeBytes("1,5", "MB")).toBe(1_572_864);
      expect(parseSizeBytes(" 2 ", "GB")).toBe(2 * 1024 ** 3);
      expect(parseSizeBytes("0", "MB")).toBe(0);
      expect(parseSizeBytes("", "MB")).toBeNull();
      expect(parseSizeBytes("-1", "MB")).toBeNull();
      expect(parseSizeBytes("abc", "MB")).toBeNull();
    });

    it("shows a size in the biggest unit that has no decimals", () => {
      expect(bytesToField(null)).toEqual({ text: "", unit: "MB" });
      expect(bytesToField(3 * 1024 ** 3)).toEqual({ text: "3", unit: "GB" });
      expect(bytesToField(5 * 1024 ** 2)).toEqual({ text: "5", unit: "MB" });
      expect(bytesToField(1536)).toEqual({ text: "1.5", unit: "KB" });
    });

    it("what is typed comes back the same", () => {
      for (const bytes of [1024, 1536, 5 * 1024 ** 2, 3 * 1024 ** 3]) {
        const { text, unit } = bytesToField(bytes);
        expect(parseSizeBytes(text, unit)).toBe(bytes);
      }
    });
  });

  describe("days", () => {
    it("a day goes from its first to its last second", () => {
      const start = dayStart("2025-03-10");
      const end = dayEnd("2025-03-10");
      expect(start).not.toBeNull();
      expect((end ?? 0) - (start ?? 0)).toBe(86_399);
      expect(toDay(start)).toBe("2025-03-10");
      expect(toDay(end)).toBe("2025-03-10");
      expect(toDay(null)).toBe("");
      expect(dayStart("not a day")).toBeNull();
    });
  });

  describe("lists", () => {
    it("splits by commas, semicolons and spaces without repeats", () => {
      expect(splitList("log, txt;tmp  log")).toEqual(["log", "txt", "tmp"]);
      expect(splitList("")).toEqual([]);
      expect(splitList("a b\nc", /\n+/)).toEqual(["a b", "c"]);
    });
  });

  describe("dropNested", () => {
    it("drops what sits inside a folder that is on the list too", () => {
      const paths = ["C:\\a\\b\\c.txt", "C:\\a", "C:\\z\\f.txt", "c:\\A\\B"];
      expect(dropNested(paths)).toEqual(["C:\\a", "C:\\z\\f.txt"]);
    });

    it("keeps a folder whose name only starts the same", () => {
      expect(dropNested(["C:\\app", "C:\\apple\\x"])).toEqual(["C:\\app", "C:\\apple\\x"]);
    });

    it("keeps one copy of the same path", () => {
      expect(dropNested(["C:\\a\\", "C:\\a"]).length).toBe(1);
    });

    it("handles a drive root and the slash of the other direction", () => {
      expect(dropNested(["C:\\x\\y", "C:\\", "D:/k/z", "D:\\k"])).toEqual(["C:\\", "D:\\k"]);
    });

    it("takes milliseconds, not seconds, for the 50 000 rows a search can select", () => {
      // The check against every folder kept took 4.8 s for 10 000 of these.
      const paths = Array.from({ length: 50_000 }, (_, i) => `C:\\d${i % 500}\\s${i % 40}\\f${i}`);
      const started = performance.now();
      const kept = dropNested(paths);
      expect(performance.now() - started).toBeLessThan(1_500);
      expect(kept.length).toBe(50_000);
    });
  });
});
