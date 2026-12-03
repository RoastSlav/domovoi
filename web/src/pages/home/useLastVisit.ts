/** When the owner last left Home, kept in this browser. */
import { useEffect, useState } from "react";

const KEY = "domovoi.lastVisit";
const DAY = 86_400_000;

function save() {
  try {
    window.localStorage.setItem(KEY, String(Date.now()));
  } catch {
    // Storage can be blocked; the next visit then falls back to the last day.
  }
}

/** The time of the last visit (ms), or a day ago; records now when the page is left or hidden. */
export function useLastVisit(): number {
  const [since] = useState(() => {
    try {
      const stored = Number(window.localStorage.getItem(KEY));
      if (Number.isFinite(stored) && stored > 0 && stored < Date.now()) {
        return stored;
      }
    } catch {
      // Fall through to the default.
    }
    return Date.now() - DAY;
  });

  useEffect(() => {
    const onHide = () => {
      if (document.visibilityState === "hidden") save();
    };
    window.addEventListener("pagehide", save);
    document.addEventListener("visibilitychange", onHide);
    return () => {
      window.removeEventListener("pagehide", save);
      document.removeEventListener("visibilitychange", onHide);
      save();
    };
  }, []);

  return since;
}
