import { useEffect, useRef, useState } from "react";

/** `value`, refreshed at most once every `ms`. The first change passes at once; the last one is never lost. */
export function useThrottledValue<T>(value: T, ms: number): T {
  const [shown, setShown] = useState(value);
  const lastRef = useRef(0);

  useEffect(() => {
    const wait = lastRef.current + ms - Date.now();
    const apply = () => {
      lastRef.current = Date.now();
      setShown(value);
    };
    if (wait <= 0) {
      apply();
      return;
    }
    const id = window.setTimeout(apply, wait);
    return () => window.clearTimeout(id);
  }, [value, ms]);

  return shown;
}
