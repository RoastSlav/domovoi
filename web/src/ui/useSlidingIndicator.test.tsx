/** The sliding highlight measures the selected option and moves the pill without remounting it. */
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { useSlidingIndicator } from "./useSlidingIndicator";

type Box = { left: number; top: number; width: number; height: number };

const initialBoxes: Record<string, Box> = {
  track: { left: 100, top: 50, width: 200, height: 40 },
  one: { left: 108, top: 54, width: 60, height: 30 },
  two: { left: 176, top: 54, width: 50, height: 30 },
};

let boxes: Record<string, Box>;

function Track({ selected }: { selected: string }) {
  const ref = useSlidingIndicator<HTMLDivElement>("[data-selected]", selected);
  return (
    <div ref={ref} data-testid="track" data-rect="track">
      <button type="button" data-rect="one" data-selected={selected === "one" ? "" : undefined}>
        One
      </button>
      <button type="button" data-rect="two" data-selected={selected === "two" ? "" : undefined}>
        Two
      </button>
    </div>
  );
}

/** A row that only appears once its page has loaded, as on a host page. */
function LateTrack({ ready }: { ready: boolean }) {
  const ref = useSlidingIndicator<HTMLDivElement>("[data-selected]", "one");
  if (!ready) return <p>Loading</p>;
  return (
    <div ref={ref} data-testid="track" data-rect="track">
      <button type="button" data-rect="one" data-selected="">
        One
      </button>
    </div>
  );
}

const pill = (track: HTMLElement) => ({
  x: track.style.getPropertyValue("--indicator-x"),
  y: track.style.getPropertyValue("--indicator-y"),
  w: track.style.getPropertyValue("--indicator-w"),
  h: track.style.getPropertyValue("--indicator-h"),
});

beforeEach(() => {
  boxes = { ...initialBoxes };
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (
    this: HTMLElement,
  ) {
    const box = boxes[this.dataset.rect ?? ""];
    return new DOMRect(box?.left, box?.top, box?.width, box?.height);
  });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("useSlidingIndicator", () => {
  test("places the highlight on the selected option", async () => {
    render(<Track selected="one" />);

    const track = screen.getByTestId("track");
    expect(pill(track)).toEqual({ x: "8px", y: "4px", w: "60px", h: "30px" });
    await waitFor(() => expect(track.dataset.indicator).toBe("ready"));
  });

  test("moves the highlight when another option is chosen", () => {
    const { rerender } = render(<Track selected="one" />);
    rerender(<Track selected="two" />);

    const track = screen.getByTestId("track");
    expect(pill(track)).toEqual({ x: "76px", y: "4px", w: "50px", h: "30px" });
  });

  test("re-measures when the row wraps to a new size", () => {
    const observers: ResizeObserverCallback[] = [];
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(callback: ResizeObserverCallback) {
          observers.push(callback);
        }
        observe() {}
        disconnect() {}
      },
    );
    render(<Track selected="two" />);

    boxes.track = { left: 100, top: 50, width: 200, height: 80 };
    boxes.two = { left: 108, top: 90, width: 50, height: 30 };
    act(() => observers.forEach((callback) => callback([], {} as ResizeObserver)));

    const track = screen.getByTestId("track");
    expect(pill(track)).toEqual({ x: "8px", y: "40px", w: "50px", h: "30px" });
  });

  test("places the highlight on a row that appears after the page has loaded", () => {
    const { rerender } = render(<LateTrack ready={false} />);
    rerender(<LateTrack ready />);

    expect(pill(screen.getByTestId("track"))).toEqual({ x: "8px", y: "4px", w: "60px", h: "30px" });
  });
});
