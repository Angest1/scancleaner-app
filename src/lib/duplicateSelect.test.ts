import { describe, expect, it } from "vitest";
import { canChoose, keepInFolder, keepOne, toSelection, toggle, totals } from "./duplicateSelect";
import type { DuplicateGroup } from "./ipcDuplicates";

const member = (path: string, modifiedTs: number) => ({
  path,
  drive: "C:\\",
  modifiedTs,
  links: 1,
});
const group: DuplicateGroup = {
  id: 4,
  size: 100,
  wasted: 200,
  members: [member("C:\\a\\long.bin", 30), member("C:\\b.bin", 20), member("C:\\a\\c.bin", 10)],
};

const left = (chosen: Map<number, Set<string>>) =>
  group.members.map((m) => m.path).filter((p) => !chosen.get(4)?.has(p));

describe("duplicate selection", () => {
  it("keeps the newest, the oldest or the shortest path", () => {
    expect(left(keepOne([group], "newest"))).toEqual(["C:\\a\\long.bin"]);
    expect(left(keepOne([group], "oldest"))).toEqual(["C:\\a\\c.bin"]);
    expect(left(keepOne([group], "shortest"))).toEqual(["C:\\b.bin"]);
  });

  it("keeps the copies of a folder and leaves alone the groups without one there", () => {
    expect(left(keepInFolder([group], "c:\\A\\"))).toEqual(["C:\\a\\long.bin", "C:\\a\\c.bin"]);
    expect(keepInFolder([group], "C:\\other").size).toBe(0);
    expect(keepInFolder([group], "C:\\").size).toBe(0);
  });

  it("never lets the last copy be chosen", () => {
    const all = keepOne([group], "newest");
    expect(canChoose(group, all, "C:\\a\\long.bin")).toBe(false);
    expect(toggle(group, all, "C:\\a\\long.bin")).toBe(all);
    expect(toggle(group, all, "C:\\b.bin").get(4)?.has("C:\\b.bin")).toBe(false);
  });

  it("sends only the groups with something chosen", () => {
    expect(toSelection([group], new Map([[4, new Set<string>()]]))).toEqual([]);
    expect(totals([group], keepOne([group], "oldest"))).toEqual({ count: 2, bytes: 200 });
  });
});
