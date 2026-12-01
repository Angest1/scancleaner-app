// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ExplorerMenuSection } from "./ExplorerMenuSection";

afterEach(cleanup);

it("turns the Explorer menu on and off", () => {
  const onChange = vi.fn();
  const { rerender } = render(<ExplorerMenuSection enabled={false} onChange={onChange} />);
  fireEvent.click(screen.getByLabelText(/Integración con el Explorador/));
  expect(onChange).toHaveBeenLastCalledWith(true);
  rerender(<ExplorerMenuSection enabled={true} onChange={onChange} />);
  fireEvent.click(screen.getByLabelText(/Integración con el Explorador/));
  expect(onChange).toHaveBeenLastCalledWith(false);
});
