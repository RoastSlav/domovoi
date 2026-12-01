/**
 * Content that opens and closes by animating its real height, so whatever sits below moves
 * smoothly instead of jumping. It keeps the content on screen until it has finished closing, and
 * while open it also glides when the content itself grows or shrinks (one form swapped for another,
 * extra fields appearing).
 */
import { useLayoutEffect, useRef, useState, type ReactNode, type TransitionEvent } from "react";
import styles from "./Collapse.module.css";

/**
 * Height "auto" to "auto" cannot transition, so a change of content while open would jump. Pin the
 * old height in pixels, then move to the new one; the stylesheet's transition does the rest, and
 * the pin is dropped when it ends so the box follows its content again. ResizeObserver reports
 * after layout and before paint, so the jump frame is never drawn.
 */
function useGlideOnResize(open: boolean) {
  const outer = useRef<HTMLDivElement>(null);
  const inner = useRef<HTMLDivElement>(null);
  const openRef = useRef(open);
  // The box's height as last drawn at rest or as last pinned.
  const last = useRef(0);
  useLayoutEffect(() => {
    openRef.current = open;
    // Closing mid-glide: drop the pin so the stylesheet's height 0 applies.
    if (!open && outer.current) outer.current.style.height = "";
  }, [open]);

  useLayoutEffect(() => {
    const box = outer.current;
    const content = inner.current;
    if (!box || !content || typeof ResizeObserver === "undefined") return;
    last.current = box.offsetHeight;
    // While the stylesheet opens or closes the box towards "auto", that transition already
    // follows the content; pinning a height then would restart the glide from a stale size.
    let running = false;
    const started = (e: globalThis.TransitionEvent) => {
      if (e.target === box && e.propertyName === "height" && box.style.height === "")
        running = true;
    };
    const stopped = (e: globalThis.TransitionEvent) => {
      if (e.target === box && e.propertyName === "height") running = false;
    };
    box.addEventListener("transitionrun", started);
    box.addEventListener("transitionend", stopped);
    box.addEventListener("transitioncancel", stopped);
    const observer = new ResizeObserver(() => {
      const pinned = box.style.height !== "";
      if (running && !pinned) return;
      const from = pinned ? box.offsetHeight : last.current;
      // Opening from nothing and closing are animated by the stylesheet already.
      if (!openRef.current || from === 0 || content.offsetHeight === 0) {
        last.current = box.offsetHeight;
        return;
      }
      // Measure the new natural height, then pin the old one without a transition (else it
      // would animate from the new height back to the old), commit it, and let the stylesheet's
      // transition carry it to the new height.
      box.style.transition = "none";
      box.style.height = "";
      const next = box.offsetHeight;
      last.current = next;
      if (next === from || window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
        box.style.transition = "";
        return;
      }
      box.style.height = `${from}px`;
      void box.offsetHeight;
      box.style.transition = "";
      box.style.height = `${next}px`;
    });
    observer.observe(content);
    return () => {
      observer.disconnect();
      box.removeEventListener("transitionrun", started);
      box.removeEventListener("transitionend", stopped);
      box.removeEventListener("transitioncancel", stopped);
    };
  }, []);

  /** Call when a height transition ends: the box is at rest, so remember its height. */
  const rest = () => {
    if (outer.current) last.current = outer.current.offsetHeight;
  };
  return { outer, inner, rest };
}

/** Shows `children` when `open`, growing to their height; closing shrinks them away first. */
export function Collapse({ open, children }: { open: boolean; children: ReactNode }) {
  const [present, setPresent] = useState(open);
  if (open && !present) {
    setPresent(true);
  }
  const { outer, inner, rest } = useGlideOnResize(open);

  const settled = (event: TransitionEvent<HTMLDivElement>) => {
    if (event.target !== event.currentTarget || event.propertyName !== "height") return;
    event.currentTarget.style.height = "";
    rest();
    if (!open) {
      setPresent(false);
    }
  };

  return (
    <div
      ref={outer}
      className={styles.collapse}
      data-collapse=""
      data-open={open || undefined}
      onTransitionEnd={settled}
      inert={!open}
    >
      <div ref={inner} className={styles.inner}>
        {present && children}
      </div>
    </div>
  );
}
