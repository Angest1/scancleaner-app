// @vitest-environment jsdom
import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { SearchQuery, SearchRow, SearchSummary } from "../lib/ipc";
import { SEARCH_DEBOUNCE_MS, emptyQuery } from "../lib/searchModel";
import { PAGE_SIZE, useSearch } from "./useSearch";

const { searchRun, searchPage } = vi.hoisted(() => ({ searchRun: vi.fn(), searchPage: vi.fn() }));
vi.mock("../lib/ipc", async (importOriginal) => {
  const real = await importOriginal<typeof import("../lib/ipc")>();
  return { ...real, api: { ...real.api, searchRun, searchPage } };
});

const named = (text: string): SearchQuery => ({
  ...emptyQuery(),
  name: { text, mode: "contains" },
});

const summary = (searchId: number, shown = 1): SearchSummary => ({
  searchId,
  totalMatches: shown,
  fileMatches: shown,
  folderMatches: 0,
  totalBytes: 10,
  shown,
  truncated: false,
  emptyQuery: false,
  cancelled: false,
  elapsedMs: 1,
});

const row = (name: string): SearchRow => ({
  driveRoot: "C:\\",
  nodeId: 1,
  name,
  fullPath: `C:\\${name}`,
  kind: "file",
  allocatedBytes: 10,
  logicalBytes: 10,
  lastWriteTs: 0,
  typeCat: "other",
  originCat: "other",
  isProtected: false,
  protectionReason: null,
  isCloudOnly: false,
  isCompressed: false,
  isHidden: false,
  isSystem: false,
  gone: false,
});

/** A promise that is settled by hand, to answer the calls out of order. */
function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

const advance = (ms: number) => act(async () => void (await vi.advanceTimersByTimeAsync(ms)));

const render = (enabled = true) =>
  renderHook(({ on }) => useSearch({ enabled: on, syncRevision: 0 }), {
    initialProps: { on: enabled },
  });

describe("useSearch", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    searchRun.mockReset();
    searchPage.mockReset();
    searchPage.mockImplementation(async (_id: number, _offset: number, limit: number) =>
      Array.from({ length: limit }, (_, i) => row(i === 0 ? "a.txt" : `f${i}.txt`)),
    );
  });
  afterEach(() => void vi.useRealTimers());

  it("asks the engine once, after the pause, when the user types fast", async () => {
    searchRun.mockResolvedValue(summary(1));
    const { result } = render();
    for (const text of ["l", "lo", "log"]) {
      act(() => result.current.setQuery(named(text)));
      await advance(SEARCH_DEBOUNCE_MS - 50);
    }
    expect(searchRun).not.toHaveBeenCalled();
    await advance(60);
    expect(searchRun).toHaveBeenCalledTimes(1);
    expect(searchRun.mock.calls[0][0].name.text).toBe("log");
    expect(result.current.summary?.searchId).toBe(1);
    expect(result.current.rowAt(0)?.name).toBe("a.txt");
  });

  it("does not search while the query has no criterion", async () => {
    const { result } = render();
    await advance(1000);
    expect(searchRun).not.toHaveBeenCalled();
    expect(result.current.summary).toBeNull();
  });

  it("does not search while it is closed", async () => {
    searchRun.mockResolvedValue(summary(1));
    const { result, rerender } = render(false);
    act(() => result.current.setQuery(named("log")));
    await advance(1000);
    expect(searchRun).not.toHaveBeenCalled();
    rerender({ on: true });
    await advance(SEARCH_DEBOUNCE_MS + 10);
    expect(searchRun).toHaveBeenCalledTimes(1);
  });

  it("ignores the answer of an older search that arrives after the newer one", async () => {
    const first = deferred<SearchSummary>();
    const second = deferred<SearchSummary>();
    searchRun.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
    const { result } = render();

    act(() => result.current.setQuery(named("a")));
    await advance(SEARCH_DEBOUNCE_MS + 10);
    act(() => result.current.setQuery(named("ab")));
    await advance(SEARCH_DEBOUNCE_MS + 10);
    expect(searchRun).toHaveBeenCalledTimes(2);

    await act(async () => second.resolve(summary(2, 1)));
    await act(async () => first.resolve(summary(1, 5)));
    expect(result.current.summary?.searchId).toBe(2);
    expect(result.current.summary?.shown).toBe(1);
    // Only the rows of the newest search were fetched.
    expect(searchPage.mock.calls.every(([id]) => id === 2)).toBe(true);
  });

  it("shows the message of an engine error, such as a bad filter", async () => {
    searchRun.mockRejectedValue(new Error("[[errors.search.sizeRange]]"));
    const { result } = render();
    act(() => result.current.setQuery(named("a")));
    await advance(SEARCH_DEBOUNCE_MS + 10);
    expect(result.current.error).toBeTruthy();
    expect(result.current.error).not.toContain("[[");
    expect(result.current.summary).toBeNull();
  });

  it("translates the reason an invalid regular expression was refused", async () => {
    // The bridge rejects with the plain text of the engine.
    searchRun.mockRejectedValue("[[errors.search.badRegex|reason=unclosed%20group]]");
    const { result } = render();
    act(() => result.current.setQuery({ ...named("(ab"), name: { text: "(ab", mode: "regex" } }));
    await advance(SEARCH_DEBOUNCE_MS + 10);
    expect(searchRun.mock.calls[0][0].name.mode).toBe("regex");
    expect(result.current.error).toBe("La expresión regular no es válida: unclosed group");
    expect(result.current.summary).toBeNull();
  });

  it("fetches a page only once, and only when the list asks for it", async () => {
    searchRun.mockResolvedValue(summary(7, PAGE_SIZE * 3));
    const { result } = render();
    act(() => result.current.setQuery(named("a")));
    await advance(SEARCH_DEBOUNCE_MS + 10);
    expect(searchPage).toHaveBeenCalledTimes(1);
    expect(searchPage).toHaveBeenCalledWith(7, 0, PAGE_SIZE);

    await act(async () => result.current.ensureRange(PAGE_SIZE + 5, PAGE_SIZE + 10));
    await act(async () => result.current.ensureRange(PAGE_SIZE + 5, PAGE_SIZE + 10));
    expect(searchPage).toHaveBeenCalledTimes(2);
    expect(searchPage).toHaveBeenLastCalledWith(7, PAGE_SIZE, PAGE_SIZE);
    expect(result.current.rowAt(PAGE_SIZE + 5)).not.toBeNull();
  });

  it("goes back to nothing when the query is cleared", async () => {
    searchRun.mockResolvedValue(summary(1));
    const { result } = render();
    act(() => result.current.setQuery(named("a")));
    await advance(SEARCH_DEBOUNCE_MS + 10);
    expect(result.current.summary).not.toBeNull();
    act(() => result.current.setQuery(emptyQuery()));
    await advance(10);
    expect(result.current.summary).toBeNull();
    expect(result.current.rowAt(0)).toBeNull();
  });
});
