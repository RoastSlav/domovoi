import { describe, expect, it } from "vitest";
import { arrangePast } from "./PastTab";
import { tagFor } from "./TagField";
import { fact } from "./testing";
import { sourceWords, trustOf } from "./tone";

const op = (outcome: string, ended_at: string) => ({ operation: { outcome, ended_at } });

describe("past work order", () => {
  const items = [
    op("succeeded", "2026-11-02T10:00:00Z"),
    op("failed", "2026-11-03T10:00:00Z"),
    op("succeeded", "2026-11-01T10:00:00Z"),
  ];

  it("keeps only the work that ended the chosen way", () => {
    expect(arrangePast(items, "failed", "newest")).toEqual([items[1]]);
    expect(arrangePast(items, "", "newest")).toHaveLength(3);
  });

  it("sorts by when the work ended, either way, and keeps the hub's order for best match", () => {
    expect(arrangePast(items, "", "newest").map((i) => i.operation.ended_at)).toEqual([
      "2026-11-03T10:00:00Z",
      "2026-11-02T10:00:00Z",
      "2026-11-01T10:00:00Z",
    ]);
    expect(arrangePast(items, "", "oldest")[0]).toBe(items[2]);
    expect(arrangePast(items, "", "relevance")).toEqual(items);
  });
});

describe("note tags", () => {
  it("takes the spelling of a tag already in use, whatever case was typed", () => {
    expect(tagFor("Power", ["power", "backup"])).toBe("power");
    expect(tagFor("  NAS  Backup ", ["NAS backup"])).toBe("NAS backup");
  });

  it("keeps a new tag in lowercase and ignores an empty one", () => {
    expect(tagFor("Electricity", ["power"])).toBe("electricity");
    expect(tagFor("   ", ["power"])).toBeNull();
  });
});

describe("trust", () => {
  it("rates the owner's word and what the host showed firm, an integration good", () => {
    expect(trustOf(fact()).level).toBe(3);
    expect(trustOf(fact({ source: "discovered" })).level).toBe(3);
    expect(trustOf(fact({ source: "integration" })).level).toBe(2);
  });

  it("rates inferences, disputes and old readings weak, and replaced facts not at all", () => {
    expect(trustOf(fact({ source: "inferred" })).level).toBe(1);
    expect(trustOf(fact({ status: "disputed" })).label).toBe("Disputed");
    expect(trustOf(fact({ status: "stale" })).label).toBe("Needs a re-check");
    expect(trustOf(fact({ status: "superseded" })).level).toBe(0);
  });
});

describe("integration names", () => {
  it("names the integration a fact came from, and says when none was named", () => {
    expect(sourceWords(fact({ source: "integration", actor: "system:home_assistant" }))).toBe(
      "From Home assistant",
    );
    expect(sourceWords(fact({ source: "integration", actor: "system:integration" }))).toBe(
      "From an unnamed integration",
    );
    expect(trustOf(fact({ source: "integration", actor: "system:uptime-kuma" })).label).toBe(
      "From Uptime kuma",
    );
  });
});
