import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ShortId } from "./ShortId";

const ID = "01a241c3-1e35-714e-9f0a-5d2b7c8e41ab";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("ShortId", () => {
  it("shows the last 8 characters and offers to expand", () => {
    render(<ShortId id={ID} what="Incident" />);
    const toggle = screen.getByRole("button", { name: "Incident id 01a241c3-…, expand" });
    expect(toggle).toHaveTextContent(`…${ID.slice(-8)}`);
    expect(toggle).toHaveAttribute("aria-expanded", "false");
  });

  it("expands to the full id and folds back on a second click", async () => {
    const user = userEvent.setup();
    render(<ShortId id={ID} what="Operation" />);
    await user.click(screen.getByRole("button", { name: /expand/ }));
    const open = screen.getByRole("button", { name: `Operation id ${ID}, collapse` });
    expect(open).toHaveAttribute("aria-expanded", "true");
    expect(open).toHaveTextContent(ID);
    await user.click(open);
    expect(screen.getByRole("button", { name: /expand/ })).toHaveAttribute(
      "aria-expanded",
      "false",
    );
  });

  it("folds back on Escape and keeps focus on the id", async () => {
    const user = userEvent.setup();
    render(<ShortId id={ID} what="Incident" />);
    await user.click(screen.getByRole("button", { name: /expand/ }));
    await user.keyboard("{Escape}");
    const toggle = screen.getByRole("button", { name: /expand/ });
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    expect(toggle).toHaveFocus();
  });

  it("copies the full id, and Copy is out of reach while folded", async () => {
    const user = userEvent.setup();
    const write = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
    render(<ShortId id={ID} what="Incident" />);
    expect(screen.getByText("Copy").closest("[inert]")).not.toBeNull();
    await user.click(screen.getByRole("button", { name: /expand/ }));
    expect(screen.getByText("Copy").closest("[inert]")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Copy the incident id" }));
    expect(write).toHaveBeenCalledWith(ID);
  });
});
