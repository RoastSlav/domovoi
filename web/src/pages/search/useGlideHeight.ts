/**
 * A box whose height follows its content with a glide, so results that grow or shrink with
 * each letter never make the box jump. Attach the ref to the box; its only child is measured.
 * The first height is set without a glide (`data-glide` comes a frame later).
 */
import { useLayoutEffect, useRef } from "react";

/** Returns the ref for the box. `content` changing re-measures at once, before paint. */
export function useGlideHeight<T extends HTMLElement>(content: unknown) {
  const box = useRef<T>(null);

  useLayoutEffect(() => {
    const el = box.current;
    const child = el?.firstElementChild;
    if (!el || !(child instanceof HTMLElement)) return undefined;
    const place = () => {
      el.style.setProperty("--glide-h", `${child.offsetHeight}px`);
      if (!el.dataset.glide) requestAnimationFrame(() => (el.dataset.glide = "on"));
    };
    place();
    const resize = typeof ResizeObserver === "undefined" ? undefined : new ResizeObserver(place);
    resize?.observe(child);
    return () => resize?.disconnect();
  }, [content]);

  return box;
}
