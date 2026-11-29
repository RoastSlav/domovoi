/**
 * A highlight that slides to the selected option of a tab row or segmented control instead of
 * jumping. It writes the selected option's box into CSS custom properties on the container
 * (`--indicator-x`, `--indicator-y`, `--indicator-w`, `--indicator-h`); the container's CSS draws
 * and animates the pill. The first placement does not animate (`data-indicator="ready"` comes after).
 */
import { useLayoutEffect, useRef } from "react";

/** Attach the returned ref to the container; `selector` finds the selected option inside it. */
export function useSlidingIndicator<T extends HTMLElement>(selector: string, selected: unknown) {
  const ref = useRef<T>(null);

  useLayoutEffect(() => {
    const container = ref.current;
    if (!container) return undefined;
    const place = () => {
      const active = container.querySelector<HTMLElement>(selector);
      if (!active) {
        container.removeAttribute("data-indicator");
        return;
      }
      const box = container.getBoundingClientRect();
      const item = active.getBoundingClientRect();
      container.style.setProperty(
        "--indicator-x",
        `${item.left - box.left - container.clientLeft}px`,
      );
      container.style.setProperty("--indicator-y", `${item.top - box.top - container.clientTop}px`);
      container.style.setProperty("--indicator-w", `${item.width}px`);
      container.style.setProperty("--indicator-h", `${item.height}px`);
      if (!container.dataset.indicator) {
        container.dataset.indicator = "placed";
        requestAnimationFrame(() => {
          container.dataset.indicator = "ready";
        });
      }
    };
    place();
    // Older browsers and the test DOM have no ResizeObserver; the pill then keeps its first place.
    const resize = typeof ResizeObserver === "undefined" ? undefined : new ResizeObserver(place);
    resize?.observe(container);
    return () => resize?.disconnect();
  }, [selector, selected]);

  return ref;
}
