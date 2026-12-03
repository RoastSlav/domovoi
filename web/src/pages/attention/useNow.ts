/** The current time, refreshed on an interval so relative times stay true. */
import { useEffect, useState } from "react";

/** Milliseconds since the epoch, updated every `everyMs` while `running`. */
export function useNow(everyMs = 1000, running = true): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!running) return undefined;
    const id = window.setInterval(() => setNow(Date.now()), everyMs);
    return () => window.clearInterval(id);
  }, [everyMs, running]);
  return now;
}
