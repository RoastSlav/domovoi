import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router";
import { afterEach, describe, expect, it, vi } from "vitest";
import { TopBar } from "./TopBar";

afterEach(cleanup);

function bar(operatorOpen: boolean, onToggleOperator = vi.fn()) {
  render(
    <MemoryRouter initialEntries={["/knowledge"]}>
      <TopBar
        onOpenMenu={vi.fn()}
        onOpenSearch={vi.fn()}
        onToggleOperator={onToggleOperator}
        operatorOpen={operatorOpen}
      />
    </MemoryRouter>,
  );
  return onToggleOperator;
}

describe("TopBar", () => {
  it("says whether the Operator panel is open, and toggles it either way", async () => {
    const toggle = bar(true);
    const button = screen.getByRole("button", { name: "Operator" });
    expect(button).toHaveAttribute("aria-expanded", "true");
    await userEvent.click(button);
    expect(toggle).toHaveBeenCalledTimes(1);
    cleanup();
    bar(false);
    expect(screen.getByRole("button", { name: "Operator" })).toHaveAttribute(
      "aria-expanded",
      "false",
    );
  });
});
