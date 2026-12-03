import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";
import { ToolChips, groupTools } from "./ToolChips";

const read = (detail: string | null, failed = false, reason: string | null = null) => ({
  tool: "journal",
  failed,
  detail,
  reason,
});

afterEach(cleanup);

describe("tool chips", () => {
  it("collapses identical reads into one chip with a count and keeps different ones apart", () => {
    const groups = groupTools([read("unit=nginx"), read("unit=nginx"), read("since=3h")]);
    expect(groups.map((g) => [g.tool.detail, g.count])).toEqual([
      ["unit=nginx", 2],
      ["since=3h", 1],
    ]);
    render(<ToolChips tools={[read("unit=nginx"), read("unit=nginx")]} host="nas" />);
    expect(screen.getAllByRole("listitem")).toHaveLength(1);
    expect(screen.getByRole("button")).toHaveTextContent("×2");
  });

  it("says what a read asked and why a failed one failed, on the chip itself", async () => {
    render(
      <ToolChips
        tools={[read("port=1900", true, "unknown read tool `ports_by_name`")]}
        host="nas"
      />,
    );
    const chip = screen.getByRole("button", { name: /journal on nas/ });
    expect(chip).toHaveAccessibleDescription(
      "Asked port=1900. Failed: unknown read tool `ports_by_name`.",
    );
    await userEvent.click(chip);
    expect(chip).toHaveAttribute("aria-expanded", "true");
    await userEvent.keyboard("{Escape}");
    expect(chip).toHaveAttribute("aria-expanded", "false");
  });

  it("says when an older answer kept no reason", () => {
    render(<ToolChips tools={[read(null, true)]} host={null} />);
    expect(screen.getByRole("button")).toHaveAccessibleDescription(/no reason was recorded/);
  });
});

describe("a read with no arguments", () => {
  it("says only how it went, never an empty Asked line", () => {
    render(
      <ToolChips
        tools={[{ tool: "listening_ports", failed: false, detail: null, reason: null }]}
        host="nas"
      />,
    );
    expect(screen.getByRole("button")).toHaveAccessibleDescription("Done.");
    expect(screen.queryByText(/Asked/)).not.toBeInTheDocument();
  });
});
