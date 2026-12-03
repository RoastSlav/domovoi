/**
 * Motion for a list whose content is replaced or grows. The list never goes empty: while the next
 * answer loads the old rows stay (the page dims them), and when it lands the new rows take their
 * place at once and settle in, while the box glides from the old height to the new one. Old and
 * new are never on screen together. An older page added below glides the box open the same way.
 */
import { useLayoutEffect, useRef, useState, type RefObject } from "react";

function reduced(): boolean {
  return (
    typeof window !== "undefined" &&
    Boolean(window.matchMedia?.("(prefers-reduced-motion: reduce)").matches)
  );
}

/**
 * Glides `el` from `start` px to its natural height, then lets it follow its content again.
 * Returns the cleanup, or nothing when there is nothing to glide.
 */
export function glideHeight(el: HTMLElement | null, start: number): (() => void) | undefined {
  if (!el || start === 0 || reduced()) return;
  const end = el.offsetHeight;
  if (end === start) return;
  el.style.overflow = "clip";
  el.style.height = `${start}px`;
  void el.offsetHeight;
  // A big move crosses the screen, so it eases in and out; the dimming keeps its own fade.
  el.style.transition =
    "height var(--duration-slow) var(--ease-in-out), opacity var(--duration-fast) var(--ease-out)";
  el.style.height = `${end}px`;
  const clear = () => {
    el.style.height = "";
    el.style.transition = "";
    el.style.overflow = "";
  };
  const ended = (e: TransitionEvent) => {
    if (e.target === el && e.propertyName === "height") clear();
  };
  el.addEventListener("transitionend", ended);
  const fallback = window.setTimeout(clear, 700);
  return () => {
    el.removeEventListener("transitionend", ended);
    window.clearTimeout(fallback);
    clear();
  };
}

/**
 * The box's height at rest, kept current. ResizeObserver reports after a commit's layout
 * effects, so when new content commits this still holds the height from before it.
 */
function useRestHeight(box: RefObject<HTMLElement | null>, present: boolean) {
  const height = useRef(0);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    height.current = el.offsetHeight;
    const observer = new ResizeObserver(() => {
      if (el.style.height === "") height.current = el.offsetHeight;
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, [box, present]);
  return height;
}

/**
 * What to show for `key`. `value` is the latest answer and `ready` says it belongs to `key` (not
 * a placeholder from the previous key). Put `box` on the element whose height should glide.
 */
export function useSwap<T>(key: string, value: T | undefined, ready: boolean) {
  const [shown, setShown] = useState<{ key: string; value: T } | null>(null);
  if (
    ready &&
    value !== undefined &&
    (shown === null || shown.key !== key || shown.value !== value)
  ) {
    setShown({ key, value });
  }
  const box = useRef<HTMLDivElement>(null);
  const height = useRestHeight(box, shown !== null);
  const shownKey = shown?.key;
  const seen = useRef<string | undefined>(undefined);
  useLayoutEffect(() => {
    const before = seen.current;
    seen.current = shownKey;
    // The first answer just appears; a different filter's answer glides from the old height.
    if (before === undefined || before === shownKey) return;
    return glideHeight(box.current, height.current);
  }, [shownKey, height]);
  return { shown, box };
}

/** Glides a list's box when `count` grows (an older page added below). Put the ref on the box. */
export function useGlideOnGrow(count: number) {
  const box = useRef<HTMLDivElement>(null);
  const height = useRestHeight(box, true);
  const counted = useRef(count);
  useLayoutEffect(() => {
    const grew = count > counted.current;
    counted.current = count;
    return grew ? glideHeight(box.current, height.current) : undefined;
  }, [count, height]);
  return box;
}
