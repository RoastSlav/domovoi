/**
 * When something opens inside a card near the bottom of the window, the window follows the card as
 * it grows, so the card's bottom stays on the window's bottom edge. It follows frame by frame while
 * the `Collapse` inside grows (the page is not tall enough to scroll to the end height at the
 * start), so both move as one. It never scrolls the pressed control out of sight under the top
 * bar, and it stops as soon as the reader scrolls themselves.
 */
import { useLayoutEffect, useRef } from "react";

/** Room kept between the card and the window's bottom edge. */
const MARGIN = 16;
/** The top bar's height plus room, so the pressed control stays readable. */
const TOP_ROOM = 56 + 16;
/** Longer than the slowest Collapse, so the follow always outlasts the growth. */
const FOLLOW_MS = 600;

/** Keeps `card`'s bottom at the window's bottom while it grows; returns a function that stops it. */
export function followBottom(card: HTMLElement, keep?: Element | null): () => void {
  let stopped = false;
  const stop = () => {
    stopped = true;
    window.removeEventListener("wheel", stop);
    window.removeEventListener("touchstart", stop);
    window.removeEventListener("keydown", stop);
  };
  window.addEventListener("wheel", stop, { passive: true });
  window.addEventListener("touchstart", stop, { passive: true });
  window.addEventListener("keydown", stop);
  const start = performance.now();
  const frame = (now: number) => {
    if (stopped) return;
    const over = card.getBoundingClientRect().bottom + MARGIN - window.innerHeight;
    const room = (keep ?? card).getBoundingClientRect().top - TOP_ROOM;
    const by = Math.min(over, room);
    if (by > 0.5) window.scrollBy({ top: by, behavior: "instant" });
    if (now - start < FOLLOW_MS) requestAnimationFrame(frame);
    else stop();
  };
  requestAnimationFrame(frame);
  return stop;
}

/**
 * Returns a ref for the card. Each time `open` turns true, the window follows the card's bottom,
 * keeping the focused control (the toggle that was pressed) in view. With `parent`, the ref sits on
 * the content and the card is its parent (a `Panel` the content does not own).
 */
export function useRevealOnOpen<T extends HTMLElement>(open: boolean, parent = false) {
  const ref = useRef<T>(null);
  const was = useRef(open);
  useLayoutEffect(() => {
    const card = parent ? ref.current?.parentElement : ref.current;
    // The follow ends by itself; no cleanup, so a re-run of this effect cannot cancel it.
    if (open && !was.current && card) followBottom(card, document.activeElement);
    was.current = open;
  }, [open, parent]);
  return ref;
}
