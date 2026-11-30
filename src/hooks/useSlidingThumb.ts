import { type RefObject, useLayoutEffect, useRef } from "react";
import { EASE_OUT, canAnimate } from "../lib/motion";

function place(track: HTMLElement, thumb: HTMLElement) {
  const target = track.querySelector<HTMLElement>('[data-active="true"]');
  thumb.style.visibility = target ? "visible" : "hidden";
  if (!target) return;
  thumb.style.width = `${target.offsetWidth}px`;
  thumb.style.height = `${target.offsetHeight}px`;
  thumb.style.transform = `translate(${target.offsetLeft}px, ${target.offsetTop}px)`;
}

/**
 * Keeps `thumb` behind the active option (`[data-active="true"]`) of `track`, and slides it there
 * when the option changes. Any other change (counts, language, resize) only places it again. It
 * starts from where it is drawn right now, so a quick second click retargets it.
 */
export function useSlidingThumb(
  track: RefObject<HTMLElement | null>,
  thumb: RefObject<HTMLElement | null>,
  active: string,
) {
  const previous = useRef<string | null>(null);

  // Every render: counts and translations change the width of an option.
  useLayoutEffect(() => {
    const trackEl = track.current;
    const el = thumb.current;
    if (!trackEl || !el) return;
    const moved = previous.current !== null && previous.current !== active;
    previous.current = active;

    const from = moved && canAnimate() ? el.getBoundingClientRect() : null;
    if (from) for (const a of el.getAnimations()) a.cancel();
    place(trackEl, el);
    if (!from || from.width === 0) return;

    const to = el.getBoundingClientRect();
    if (to.width === 0) return;
    const rest = el.style.transform;
    const delta = `translate(${from.left - to.left}px, ${from.top - to.top}px)`;
    const scale = `scale(${from.width / to.width}, ${from.height / to.height})`;
    el.animate([{ transform: `${delta} ${rest} ${scale}` }, { transform: rest }], {
      duration: 220,
      easing: EASE_OUT,
    });
  });

  useLayoutEffect(() => {
    const trackEl = track.current;
    const el = thumb.current;
    if (!trackEl || !el || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => place(trackEl, el));
    observer.observe(trackEl);
    return () => observer.disconnect();
  }, [track, thumb]);
}
