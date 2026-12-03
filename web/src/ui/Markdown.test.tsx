import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { blocksOf, Markdown } from "./Markdown";

afterEach(cleanup);

describe("Markdown from a model", () => {
  it("draws lists, bold and inline code as elements", () => {
    const { container } = render(
      <Markdown text={"Disks:\n\n- **Root**: `/` is fine\n- Swap barely used"} />,
    );
    expect(container.querySelectorAll("ul li")).toHaveLength(2);
    expect(screen.getByText("Root").tagName).toBe("STRONG");
    expect(screen.getByText("/").tagName).toBe("CODE");
  });

  it("keeps underscores inside a word as text, and still reads _word_ as emphasis", () => {
    const { container } = render(<Markdown text="hidpp_battery_0 is _low_" />);
    expect(container.textContent).toBe("hidpp_battery_0 is low");
    expect(container.querySelectorAll("em")).toHaveLength(1);
    expect(container.querySelector("em")?.textContent).toBe("low");
  });

  it("never turns a link into a link: the text is untrusted", () => {
    const { container } = render(<Markdown text="See [the docs](https://evil.example)" />);
    expect(container.querySelector("a")).toBeNull();
    expect(screen.getByText(/the docs/)).toBeInTheDocument();
    expect(screen.getByText("(https://evil.example)")).toBeInTheDocument();
  });

  it("hides the opening mark of a code span still being written", () => {
    render(<Markdown text="Battery: `hidpp_batt" />);
    expect(screen.getByText("Battery: hidpp_batt")).toBeInTheDocument();
  });

  it("runs an unclosed code fence to the end while it streams", () => {
    const { container } = render(<Markdown text={"Run:\n\n```\nsystemctl status nginx"} />);
    expect(container.querySelector("pre")?.textContent).toBe("systemctl status nginx");
  });

  it("draws a pipe table with its header, and a rule", () => {
    expect(blocksOf("| Range | What |\n| --- | :-: |\n| 10.8.0.0/24 | WireGuard |\n\n---")).toEqual(
      [
        { kind: "table", head: ["Range", "What"], rows: [["10.8.0.0/24", "WireGuard"]] },
        { kind: "rule" },
      ],
    );
  });

  it("leaves pipes without a divider row as a paragraph", () => {
    expect(blocksOf("| not a table |")).toEqual([{ kind: "p", text: "| not a table |" }]);
  });
});
