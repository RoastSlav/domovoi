/**
 * Streamed text arrives in bursts. While `active`, this reveals it a few characters per frame,
 * faster when it falls behind, so the answer flows in instead of jumping a chunk at a time. When
 * the text is replaced (a new attempt) it starts over; when not active it shows everything.
 */
import { useEffect, useRef, useState } from "react";

/** The part of `target` to show now. */
export function useSmoothText(target: string, active: boolean): string {
  const reduce =
    typeof window !== "undefined" &&
    Boolean(window.matchMedia?.("(prefers-reduced-motion: reduce)").matches);
  const animate = active && !reduce;
  const [shown, setShown] = useState("");
  // How far the reveal got, kept across bursts so each one continues where the last stopped.
  const reached = useRef("");

  useEffect(() => {
    if (!animate) return undefined;
    let now = target.startsWith(reached.current) ? reached.current : "";
    let frame = 0;
    const step = () => {
      const behind = target.length - now.length;
      // Catch up within about ten frames, never slower than two characters a frame.
      now = target.slice(0, now.length + Math.max(2, Math.ceil(behind / 10)));
      reached.current = now;
      setShown(now);
      if (now.length < target.length) frame = requestAnimationFrame(step);
    };
    if (now.length < target.length) frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [target, animate]);

  // Without the reveal, or once it caught up, the whole text shows.
  return animate && target.startsWith(shown) ? shown : target;
}
