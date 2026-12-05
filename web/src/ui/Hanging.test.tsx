import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Hanging } from "./Hanging";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

/** A window `width` wide, and a button whose card is 327 wide and sits `left` from the edge. */
function layout(width: number, left: number) {
  vi.spyOn(document.documentElement, "clientWidth", "get").mockReturnValue(width);
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({
    left,
    right: left + 60,
    top: 0,
    bottom: 0,
    width: 60,
    height: 0,
    x: left,
    y: 0,
    toJSON: () => ({}),
  });
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(327);
}

const shiftOf = () =>
  Number.parseFloat(screen.getByRole("group").style.getPropertyValue("--shift"));

describe("Hanging", () => {
  it("moves a card that would run past the window's right edge back inside it", async () => {
    layout(375, 300);
    render(
      <Hanging label="Test" cardLabel="Confirm">
        {() => <button>Go</button>}
      </Hanging>,
    );
    await userEvent.setup().click(screen.getByRole("button", { name: "Test" }));
    // 300 + 327 = 627 must end at 375 - 12 = 363.
    expect(shiftOf()).toBe(-264);
  });

  it("places an open card again when the window narrows", async () => {
    layout(1440, 300);
    render(
      <Hanging label="Test" cardLabel="Confirm">
        {() => <button>Go</button>}
      </Hanging>,
    );
    await userEvent.setup().click(screen.getByRole("button", { name: "Test" }));
    expect(shiftOf()).toBe(0);
    layout(375, 300);
    act(() => {
      window.dispatchEvent(new Event("resize"));
    });
    await act(async () => {
      await new Promise((done) => setTimeout(done, 100));
    });
    expect(shiftOf()).toBe(-264);
  });

  it("follows the layout while it settles after a resize, not the first frame's", async () => {
    layout(1440, 300);
    render(
      <Hanging label="Test" cardLabel="Confirm">
        {() => <button>Go</button>}
      </Hanging>,
    );
    await userEvent.setup().click(screen.getByRole("button", { name: "Test" }));
    // The window narrows while the row is still easing into place 88 px to the right...
    layout(375, 388);
    act(() => {
      window.dispatchEvent(new Event("resize"));
    });
    // ...and then settles where it belongs.
    layout(375, 57);
    await act(async () => {
      await new Promise((done) => setTimeout(done, 100));
    });
    expect(shiftOf()).toBe(-21);
  });
});
