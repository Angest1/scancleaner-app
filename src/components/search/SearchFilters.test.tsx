// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { emptyQuery } from "../../lib/searchModel";
import { SearchBar } from "./SearchBar";
import { SearchFilters } from "./SearchFilters";
import { SearchResults } from "./SearchResults";

afterEach(cleanup);

describe("search filters", () => {
  it("offers hidden and system as three-state choices", () => {
    const onChange = vi.fn();
    render(<SearchFilters query={emptyQuery()} drives={["C:\\"]} onChange={onChange} />);
    const hidden = screen.getByLabelText("Ocultos") as HTMLSelectElement;
    const system = screen.getByLabelText("De sistema") as HTMLSelectElement;
    expect(hidden.value).toBe("any");
    expect(system.value).toBe("any");

    fireEvent.change(hidden, { target: { value: "yes" } });
    expect(onChange).toHaveBeenLastCalledWith({ hidden: true });
    fireEvent.change(system, { target: { value: "no" } });
    expect(onChange).toHaveBeenLastCalledWith({ system: false });
    fireEvent.change(hidden, { target: { value: "any" } });
    expect(onChange).toHaveBeenLastCalledWith({ hidden: null });
  });

  it("shows the state a saved search had", () => {
    const query = { ...emptyQuery(), hidden: true, system: false };
    render(<SearchFilters query={query} drives={[]} onChange={() => {}} />);
    expect((screen.getByLabelText("Ocultos") as HTMLSelectElement).value).toBe("yes");
    expect((screen.getByLabelText("De sistema") as HTMLSelectElement).value).toBe("no");
  });
});

describe("size filter", () => {
  it("says so when the text is not a size instead of ignoring it", () => {
    const onChange = vi.fn();
    render(<SearchFilters query={emptyQuery()} drives={[]} onChange={onChange} />);
    const min = screen.getByLabelText("Mínimo");
    expect(screen.queryByRole("alert")).toBeNull();

    fireEvent.change(min, { target: { value: "abc" } });
    expect(screen.getByRole("alert").textContent).toContain("no es un tamaño");
    expect(min.getAttribute("aria-invalid")).toBe("true");
    expect(onChange).toHaveBeenLastCalledWith({ minBytes: null, maxBytes: null });

    fireEvent.change(min, { target: { value: "2,5" } });
    expect(screen.queryByRole("alert")).toBeNull();
    expect(onChange).toHaveBeenLastCalledWith({ minBytes: 2.5 * 1024 ** 2, maxBytes: null });
  });
});

describe("regex mode", () => {
  it("is one of the ways to compare the name", () => {
    const onNameChange = vi.fn();
    render(
      <SearchBar
        query={{ ...emptyQuery(), name: { text: "^a.*", mode: "contains" } }}
        filterCount={0}
        filtersOpen={false}
        filtersId="f"
        inputRef={{ current: null }}
        onNameChange={onNameChange}
        onToggleFilters={() => {}}
      />,
    );
    const mode = screen.getByLabelText("Cómo se compara el nombre") as HTMLSelectElement;
    expect([...mode.options].map((o) => o.value)).toEqual(["contains", "wildcard", "regex"]);
    fireEvent.change(mode, { target: { value: "regex" } });
    expect(onNameChange).toHaveBeenCalledWith({ text: "^a.*", mode: "regex" });
  });

  it("shows the error of an invalid expression instead of the list", () => {
    render(
      <SearchResults
        summary={null}
        error="La expresión regular no es válida: hay un paréntesis abierto que no se cierra."
        idle={false}
        version={0}
        sort={{ key: "size", descending: true }}
        selected={new Map()}
        rowAt={() => null}
        ensureRange={() => {}}
        onSort={() => {}}
        onToggle={() => {}}
        onToggleAll={() => {}}
        onOpenLocation={() => {}}
      />,
    );
    expect(
      screen.getByText(
        /La expresión regular no es válida: hay un paréntesis abierto que no se cierra./,
      ),
    ).toBeTruthy();
  });
});
