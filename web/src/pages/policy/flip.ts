/**
 * Rows that change place slide from where they were to where they are, instead of teleporting
 * (a rule removed from a draft slides down into "Removed"; Put back slides it home). After each
 * render, every element marked `data-flip="<id>"` inside the list is compared with its place on
 * the last render, relative to the list, and drawn back at the old place, then eased to the new.
 */
import { useId, useLayoutEffect, useRef } from "react";

/** How long a moved row takes to settle, in ms; matches the list's other movement. */
const SETTLE_MS = 300;
const EASE_OUT = "cubic-bezier(0.16, 1, 0.3, 1)";

/** Returns the attribute to put on the list; rows inside it carry `data-flip` with a stable id. */
export function useFlip(): { "data-flip-list": string } {
  const list = useId();
  const last = useRef(new Map<string, { x: number; y: number }>());

  useLayoutEffect(() => {
    const root = document.querySelector(`[data-flip-list="${CSS.escape(list)}"]`);
    if (!root) return;
    const origin = root.getBoundingClientRect();
    const still = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
    const next = new Map<string, { x: number; y: number }>();
    root.querySelectorAll<HTMLElement>("[data-flip]").forEach((el) => {
      const id = el.dataset.flip;
      if (!id) return;
      // A slide still running (the list re-rendered mid-move): note how far off its place the row
      // is drawn right now, then stop it, so the row is measured where it really sits.
      const running = typeof el.getAnimations === "function" ? el.getAnimations() : [];
      const sliding = running.filter((a) => a.id === "flip");
      let off = { x: 0, y: 0 };
      if (sliding.length > 0) {
        const m = new DOMMatrixReadOnly(getComputedStyle(el).transform);
        off = { x: m.m41, y: m.m42 };
        sliding.forEach((a) => a.cancel());
      }
      const box = el.getBoundingClientRect();
      const at = { x: box.left - origin.left, y: box.top - origin.top };
      next.set(id, at);
      const was = last.current.get(id);
      if (!was || still || typeof el.animate !== "function") return;
      // Start from where the row was last seen on screen: its old place plus any offset it had.
      const dx = was.x + off.x - at.x;
      const dy = was.y + off.y - at.y;
      if (Math.abs(dx) < 1 && Math.abs(dy) < 1) return;
      el.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }], {
        id: "flip",
        duration: SETTLE_MS,
        easing: EASE_OUT,
        // Hold the starting offset until the first frame, so the row never flashes at its new place.
        fill: "backwards",
      });
    });
    last.current = next;
  });

  return { "data-flip-list": list };
}
