import { type RefObject, useLayoutEffect } from "react";
import { canAnimate } from "../lib/motion";

const EXIT_MS = 160;

/**
 * Plays the exit of an overlay whose owner removed it at once (a footer button that only drops the
 * state). An inert copy fades out in its place. `left` says the overlay already played its own exit.
 */
export function useExitGhost(
  overlay: RefObject<HTMLElement | null>,
  left: RefObject<boolean>,
  panel: "modal" | "drawer",
) {
  useLayoutEffect(() => {
    const node = overlay.current;
    return () => {
      if (!node || left.current || !canAnimate()) return;
      const ghost = node.cloneNode(true) as HTMLElement;
      // React's development double run also gets here, with the overlay still on screen.
      queueMicrotask(() => {
        if (node.isConnected) return;
        for (const el of ghost.querySelectorAll("[id]")) el.removeAttribute("id");
        ghost.inert = true;
        ghost.setAttribute("aria-hidden", "true");
        ghost.classList.replace("animate-backdrop-in", "animate-backdrop-out");
        ghost
          .querySelector(`.animate-${panel}-in`)
          ?.classList.replace(`animate-${panel}-in`, `animate-${panel}-out`);
        document.body.appendChild(ghost);
        window.setTimeout(() => ghost.remove(), EXIT_MS);
      });
    };
  }, [overlay, left, panel]);
}
