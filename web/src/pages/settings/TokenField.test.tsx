import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { TokenField } from "./TokenField";

afterEach(cleanup);

const field = (items: string[]) => <TokenField id="t" items={items} onChange={() => undefined} />;

describe("TokenField", () => {
  it("lets a taken-away chip shrink out, then drops it, without re-rendering forever", () => {
    const { rerender, container } = render(field(["10.0.0.1", "10.0.0.2"]));
    rerender(field(["10.0.0.1"]));
    rerender(field(["10.0.0.1"]));
    const leaving = container.querySelector("[data-leaving]");
    expect(leaving).toHaveTextContent("10.0.0.2");
    expect(screen.queryByRole("button", { name: "Remove 10.0.0.2" })).not.toBeInTheDocument();
    // jsdom has no AnimationEvent, so React listens for the prefixed name there.
    fireEvent.animationEnd(leaving as Element);
    fireEvent(leaving as Element, new Event("webkitAnimationEnd", { bubbles: true }));
    expect(container.querySelector("[data-leaving]")).toBeNull();
    expect(container).not.toHaveTextContent("10.0.0.2");
  });

  it("puts a chip added again at the end, not where it used to be", () => {
    const { rerender, container } = render(field(["a", "b", "c"]));
    rerender(field(["b", "c"]));
    rerender(field(["b", "c", "a"]));
    const chips = [...container.querySelectorAll("code")].map((c) => c.textContent);
    expect(chips).toEqual(["b", "c", "a"]);
  });
});
