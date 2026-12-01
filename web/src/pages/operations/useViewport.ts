/**
 * Pan and zoom for the operation graph. Dragging pans; the buttons zoom and fit; a wheel zooms
 * only with Ctrl (or a pinch, which browsers report as Ctrl), so plain scrolling still scrolls
 * the page. A drag shorter than a few pixels is a click and reaches the node under it.
 */
import { useCallback, useEffect, useRef, useState, type PointerEvent } from "react";

/** Where the graph sits: its offset and scale. */
export type View = { x: number; y: number; scale: number };

const MIN = 0.35;
const MAX = 1.6;
const MARGIN = 16;
const READABLE = 0.8;

function clamp(scale: number): number {
  return Math.min(MAX, Math.max(MIN, scale));
}

/** Pan and zoom state for content of `width` by `height` inside the returned container. */
export function useViewport(width: number, height: number, viewHeight: number) {
  const box = useRef<HTMLDivElement>(null);
  const [boxWidth, setBoxWidth] = useState(0);
  const [view, setView] = useState<View>({ x: 0, y: 0, scale: 1 });
  const [dragging, setDragging] = useState(false);
  const drag = useRef<{ x: number; y: number; from: View; moved: boolean } | null>(null);
  const fitted = useRef(false);
  const dragged = useRef(false);

  useEffect(() => {
    const el = box.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => setBoxWidth(el.clientWidth));
    observer.observe(el);
    setBoxWidth(el.clientWidth);
    return () => observer.disconnect();
  }, []);

  /**
   * The whole graph in view, never larger than its natural size. The first view stops at
   * READABLE so the text stays legible; the rest is a drag away, and Fit shows it all.
   */
  const fit = useCallback(
    (floor = MIN) => {
      if (!boxWidth) return;
      const whole = Math.min(
        1,
        (boxWidth - 2 * MARGIN) / width,
        (viewHeight - 2 * MARGIN) / height,
      );
      const scale = clamp(Math.max(floor, whole));
      setView({
        scale,
        x: Math.max(MARGIN, (boxWidth - width * scale) / 2),
        y: Math.max(MARGIN, (viewHeight - height * scale) / 2),
      });
    },
    [boxWidth, width, height, viewHeight],
  );

  useEffect(() => {
    if (boxWidth && !fitted.current) {
      fitted.current = true;
      fit(READABLE);
    }
  }, [boxWidth, fit]);

  /** Zooms by `factor` around the centre of the view. */
  const zoomBy = useCallback(
    (factor: number) => {
      setView((v) => {
        const scale = clamp(v.scale * factor);
        const cx = boxWidth / 2;
        const cy = viewHeight / 2;
        return {
          scale,
          x: cx - ((cx - v.x) * scale) / v.scale,
          y: cy - ((cy - v.y) * scale) / v.scale,
        };
      });
    },
    [boxWidth, viewHeight],
  );

  /** Moves the view so the rectangle (in graph units) is in sight, centring it when it is not. */
  const reveal = useCallback(
    (rx: number, ry: number, rw: number, rh: number) => {
      setView((v) => {
        const left = v.x + rx * v.scale;
        const top = v.y + ry * v.scale;
        const inside =
          left >= 0 &&
          top >= 0 &&
          left + rw * v.scale <= boxWidth &&
          top + rh * v.scale <= viewHeight;
        if (inside || !boxWidth) return v;
        return {
          scale: v.scale,
          x: boxWidth / 2 - (rx + rw / 2) * v.scale,
          y: viewHeight / 2 - (ry + rh / 2) * v.scale,
        };
      });
    },
    [boxWidth, viewHeight],
  );

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    dragged.current = false;
    drag.current = { x: event.clientX, y: event.clientY, from: view, moved: false };
  };
  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d) return;
    const dx = event.clientX - d.x;
    const dy = event.clientY - d.y;
    if (!d.moved && Math.hypot(dx, dy) < 4) return;
    if (!d.moved) {
      d.moved = true;
      setDragging(true);
      event.currentTarget.setPointerCapture(event.pointerId);
    }
    setView({ ...d.from, x: d.from.x + dx, y: d.from.y + dy });
  };
  const onPointerUp = (event: PointerEvent<HTMLDivElement>) => {
    if (drag.current?.moved) {
      event.currentTarget.releasePointerCapture(event.pointerId);
      // A drag is not a click on whatever node it ended over.
      dragged.current = true;
    }
    drag.current = null;
    setDragging(false);
  };
  // React listens to the wheel passively, so the zoom listener is attached by hand.
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const onWheel = (event: globalThis.WheelEvent) => {
      if (!event.ctrlKey && !event.metaKey) return;
      event.preventDefault();
      zoomBy(event.deltaY < 0 ? 1.12 : 1 / 1.12);
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [zoomBy]);

  return {
    box,
    view,
    dragging,
    fit,
    zoomBy,
    reveal,
    handlers: { onPointerDown, onPointerMove, onPointerUp, onPointerCancel: onPointerUp },
    /** Whether the pointer just dragged, so the click that follows is not a node click. */
    wasDrag: () => dragged.current,
  };
}
