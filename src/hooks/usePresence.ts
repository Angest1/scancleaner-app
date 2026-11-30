import { useEffect, useState } from "react";

/** Keeps an element mounted while it leaves. `visible` drives its `data-open`. */
export function usePresence(open: boolean, exitMs = 170) {
  const [mounted, setMounted] = useState(open);
  const [visible, setVisible] = useState(false);

  useEffect(() => {
    if (open) {
      setMounted(true);
      // Two frames: the closed state has to be painted before the transition starts.
      let raf = window.requestAnimationFrame(() => {
        raf = window.requestAnimationFrame(() => setVisible(true));
      });
      return () => window.cancelAnimationFrame(raf);
    }
    setVisible(false);
    const timer = window.setTimeout(() => setMounted(false), exitMs);
    return () => window.clearTimeout(timer);
  }, [open, exitMs]);

  return { mounted: mounted || open, visible };
}
