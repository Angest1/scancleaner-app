/** Same curve as `--ease-out` in tokens.css, for the Web Animations API. */
export const EASE_OUT = "cubic-bezier(0.23, 1, 0.32, 1)";

/** False with reduced motion, and where there are no Web Animations (tests). */
export function canAnimate(): boolean {
  return (
    typeof Element.prototype.animate === "function" &&
    !window.matchMedia?.("(prefers-reduced-motion: reduce)").matches &&
    !document.querySelector('[data-reduced-motion="true"]')
  );
}
