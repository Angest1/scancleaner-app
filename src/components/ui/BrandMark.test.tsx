import { render } from "@testing-library/react";
import { expect, it } from "vitest";
import { BrandMark } from "./BrandMark";

// The sidebar and the header mount it at once and one of them is hidden.
it("paints each mark with its own gradient", () => {
  const { container } = render(
    <>
      <BrandMark />
      <BrandMark />
    </>,
  );
  const ids = [...container.querySelectorAll("svg")].map((svg) => {
    const id = svg.querySelector("linearGradient")?.id;
    expect(svg.querySelector("rect")?.getAttribute("fill")).toBe(`url(#${id})`);
    return id;
  });
  expect(new Set(ids).size).toBe(2);
});
