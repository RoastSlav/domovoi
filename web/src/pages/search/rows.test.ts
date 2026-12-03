import { describe, expect, it } from "vitest";
import type { Hit } from "./hits";
import { groupStep, resultCount, resultRows } from "./rows";

const hit = (key: string, kind: Hit["kind"] = "host"): Hit => ({
  key,
  kind,
  title: key,
  marks: [],
  meta: [],
  icon: "hosts",
  tone: "soft",
  to: `/x/${key}`,
  score: 1,
});

const groups = [
  { kind: "host" as const, total: 3, hits: [hit("a"), hit("b")] },
  { kind: "note" as const, total: 1, hits: [hit("c", "note")] },
];

describe("palette rows", () => {
  it("heads each group with its kind and count and ends with the question for the Operator", () => {
    const rows = resultRows(groups, " nas ");
    expect(rows.map((r) => r.heading)).toEqual(["Hosts", undefined, "Notes", "Ask"]);
    expect(rows[0]?.count).toBe(3);
    expect(rows.at(-1)?.hit.ask).toBe("nas");
    expect(resultCount(groups)).toBe(4);
  });

  it("steps by group with Tab, going back to the group's start first", () => {
    const rows = resultRows(groups, "nas");
    expect(groupStep(rows, 0, 1)).toBe(2);
    expect(groupStep(rows, 3, 1)).toBe(0);
    expect(groupStep(rows, 1, -1)).toBe(0);
    expect(groupStep(rows, 2, -1)).toBe(0);
    expect(groupStep(rows, 0, -1)).toBe(3);
  });
});
