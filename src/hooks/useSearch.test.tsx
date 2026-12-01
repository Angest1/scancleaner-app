// @vitest-environment jsdom
import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { SearchQuery, SearchRow, SearchSummary } from "../lib/ipc";
import { SEARCH_DEBOUNCE_MS, SEARCH_REFRESH_MS, emptyQuery } from "../lib/searchModel";
import { PAGE_SIZE, useSearch } from "./useSearch";

const { searchRun, searchPage, searchRevalidate } = vi.hoisted(() => ({
  searchRun: vi.fn(),
  searchPage: vi.fn(),
  searchRevalidate: vi.fn(),
}));
vi.mock("../lib/ipc", async (importOriginal) => {
  const real = await importOriginal<typeof import("../lib/ipc")>();
  return { ...real, api: { ...real.api, searchRun, searchPage, searchRevalidate } };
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
  renderHook(({ on, rev }) => useSearch({ enabled: on, syncRevision: rev }), {
    initialProps: { on: enabled, rev: 0 },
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
    rerender({ on: true, rev: 0 });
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
    searchRun.mockRejectedValue("[[errors.search.regexUnclosedGroup]]");
    const { result } = render();
    act(() => result.current.setQuery({ ...named("(ab"), name: { text: "(ab", mode: "regex" } }));
    await advance(SEARCH_DEBOUNCE_MS + 10);
    expect(searchRun.mock.calls[0][0].name.mode).toBe("regex");
    expect(result.current.error).toBe(
      "La expresión regular no es válida: hay un paréntesis abierto que no se cierra.",
    );
    expect(result.current.summary).toBeNull();
  });

  it("shows the technical reason of an uncommon regular expression error as a detail", async () => {
    searchRun.mockRejectedValue("[[errors.search.badRegex|reason=bad%20repetition]]");
    const { result } = render();
    act(() =>
      result.current.setQuery({ ...named("a{2,1}"), name: { text: "a{2,1}", mode: "regex" } }),
    );
    await advance(SEARCH_DEBOUNCE_MS + 10);
    expect(result.current.error).toBe(
      "La expresión regular no es válida. Detalle técnico (en inglés): bad repetition",
    );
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

  describe("when the index changes under the results", () => {
    async function withResults(shown = PAGE_SIZE * 3) {
      let next = 1;
      searchRun.mockImplementation(async () => summary(next++, shown));
      const hook = render();
      act(() => hook.result.current.setQuery(named("a")));
      await advance(SEARCH_DEBOUNCE_MS + 10);
      await act(async () => hook.result.current.ensureRange(PAGE_SIZE + 5, PAGE_SIZE + 10));
      return hook;
    }

    it("asks again at a calm pace, however often the index changes", async () => {
      const { result, rerender } = await withResults();
      expect(searchRun).toHaveBeenCalledTimes(1);
      // Four changes a second for five seconds.
      for (let rev = 1; rev <= 20; rev++) {
        rerender({ on: true, rev });
        await advance(250);
      }
      await advance(SEARCH_REFRESH_MS);
      const refreshes = searchRun.mock.calls.length - 1;
      expect(refreshes).toBeGreaterThanOrEqual(2);
      expect(refreshes).toBeLessThanOrEqual(Math.ceil(5_000 / SEARCH_REFRESH_MS) + 1);
      expect(result.current.summary?.searchId).toBe(searchRun.mock.calls.length);
    });

    it("keeps the rows on screen until the new ones are ready, and the scroll page with them", async () => {
      const { result, rerender } = await withResults();
      const generation = result.current.generation;
      const gate = deferred<SearchSummary>();
      searchRun.mockReturnValueOnce(gate.promise);
      rerender({ on: true, rev: 1 });
      await advance(10);

      // The refresh is running: nothing was emptied.
      expect(result.current.rowAt(PAGE_SIZE + 5)).not.toBeNull();
      expect(result.current.summary?.searchId).toBe(1);

      searchPage.mockClear();
      await act(async () => gate.resolve(summary(9, PAGE_SIZE * 3)));
      await advance(10);
      expect(result.current.summary?.searchId).toBe(9);
      expect(result.current.generation).toBe(generation);
      // The page the user was looking at came with the answer.
      expect(searchPage).toHaveBeenCalledWith(9, PAGE_SIZE, PAGE_SIZE);
      expect(result.current.rowAt(PAGE_SIZE + 5)).not.toBeNull();
    });

    it("a new query is another generation, a refresh is not", async () => {
      const { result, rerender } = await withResults();
      const first = result.current.generation;
      rerender({ on: true, rev: 1 });
      await advance(SEARCH_REFRESH_MS);
      expect(result.current.generation).toBe(first);
      act(() => result.current.setQuery(named("ab")));
      await advance(SEARCH_DEBOUNCE_MS + 10);
      expect(result.current.generation).toBeGreaterThan(first);
    });
  });

  it("tells the engine to stop when the text is emptied or the search is closed", async () => {
    const never = new Promise<SearchSummary>(() => {});
    searchRun.mockReturnValueOnce(never).mockResolvedValue({ ...summary(0, 0), emptyQuery: true });
    const { result, rerender } = render();
    act(() => result.current.setQuery(named("a")));
    await advance(SEARCH_DEBOUNCE_MS + 10);
    expect(searchRun).toHaveBeenCalledTimes(1);

    act(() => result.current.setQuery(emptyQuery()));
    await advance(10);
    expect(searchRun).toHaveBeenCalledTimes(2);
    expect(searchRun.mock.calls[1][0]).toEqual(emptyQuery());

    // The same when it is closed in the middle of a search.
    searchRun.mockReset();
    searchRun.mockReturnValueOnce(never).mockResolvedValue({ ...summary(0, 0), emptyQuery: true });
    act(() => result.current.setQuery(named("b")));
    await advance(SEARCH_DEBOUNCE_MS + 10);
    rerender({ on: false, rev: 0 });
    await advance(10);
    expect(searchRun).toHaveBeenCalledTimes(2);
    expect(searchRun.mock.calls[1][0]).toEqual(emptyQuery());
  });

  it("does not ask again for ever when a page keeps failing", async () => {
    searchRun.mockImplementation(async () => summary(1, PAGE_SIZE * 3));
    const { result } = render();
    act(() => result.current.setQuery(named("a")));
    await advance(SEARCH_DEBOUNCE_MS + 10);
    searchPage.mockRejectedValue("[[errors.search.expired]]");
    for (let i = 0; i < 12; i++) {
      await act(async () => result.current.ensureRange(PAGE_SIZE + 5, PAGE_SIZE + 10));
      await advance(SEARCH_DEBOUNCE_MS + 10);
    }
    // The first run and a couple of tries, then the error is shown instead.
    expect(searchRun.mock.calls.length).toBeLessThanOrEqual(4);
    expect(result.current.error).toBeTruthy();
  });

  it("selecting everything gives nothing back if the results were replaced while reading", async () => {
    let next = 1;
    searchRun.mockImplementation(async () => summary(next++, PAGE_SIZE * 3));
    const { result, rerender } = render();
    act(() => result.current.setQuery(named("a")));
    await advance(SEARCH_DEBOUNCE_MS + 10);
    const gate = deferred<SearchRow[]>();
    searchPage.mockReturnValueOnce(gate.promise);
    const reading = result.current.fetchAll();
    // A refresh lands while the rows are being read.
    rerender({ on: true, rev: 1 });
    await advance(SEARCH_REFRESH_MS);
    await advance(10);
    expect(result.current.summary?.searchId).toBe(2);
    await act(async () => gate.resolve([row("old.txt")]));
    expect(await reading).toBeNull();
  });
  it("revalidating asks for the paths, not for the pages of the list", async () => {
    searchRun.mockImplementation(async () => summary(1, 40_000));
    searchPage.mockResolvedValue([row("a.txt")]);
    searchRevalidate.mockResolvedValue([row("a.txt")]);
    const { result } = render();
    act(() => result.current.setQuery(named("a")));
    await advance(SEARCH_DEBOUNCE_MS + 10);
    searchPage.mockClear();
    const rows = await result.current.revalidate(["C:a.txt"]);
    expect(rows).toEqual([row("a.txt")]);
    expect(searchRevalidate).toHaveBeenCalledWith(1, ["C:a.txt"]);
    expect(searchPage).not.toHaveBeenCalled();
  });

  it("revalidating gives nothing back, and no error, if the engine already swapped the search", async () => {
    searchRun.mockImplementation(async () => summary(1, 10));
    searchPage.mockResolvedValue([row("a.txt")]);
    searchRevalidate.mockRejectedValue("[[errors.search.expired]]");
    const { result } = render();
    act(() => result.current.setQuery(named("a")));
    await advance(SEARCH_DEBOUNCE_MS + 10);
    expect(await result.current.revalidate(["C:a.txt"])).toBeNull();
    expect(result.current.error).toBeNull();
  });
});
