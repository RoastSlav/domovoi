import { describe, expect, it } from "vitest";
import { needsItems } from "./NeedsYou";
import { fact, names } from "./testing";
import { askOf, rowTone, sourceLook } from "./tone";
import { hostOf, needsPassword, parseSubject, relationVerb, subjectName, valueText } from "./words";

describe("knowledge words", () => {
  it("reads containers and services as belonging to their host", () => {
    expect(parseSubject("container:id-nas/immich")).toEqual({
      kind: "container",
      hostId: "id-nas",
      name: "immich",
    });
    expect(hostOf("unit:id-pi/caddy.service")).toBe("id-pi");
    expect(hostOf("entity:ent-b2")).toBeNull();
  });

  it("names subjects as people know them, and says when one is gone", () => {
    expect(subjectName("host:id-nas", names)).toBe("nas");
    expect(subjectName("entity:ent-b2", names)).toBe("B2 home-hub");
    expect(subjectName("host:id-gone", names)).toBe("a removed host");
  });

  it("writes a maintenance window in the given zone, with the end's date only when it differs", () => {
    const value = { starts_at: "2026-12-06T02:00:00Z", ends_at: "2026-12-06T05:00:00Z" };
    expect(valueText("maintenance_window", value, names, "Europe/Sofia")).toBe(
      "2026-12-06 04:00 to 07:00",
    );
    expect(valueText("trusted_cidr", { cidr: "192.168.1.0/24" }, names)).toBe("192.168.1.0/24");
    expect(valueText("role", null, names)).toBe("removed");
  });

  it("asks for a password only for the facts that widen what Domovoi may reach", () => {
    expect(needsPassword("trusted_cidr")).toBe(true);
    expect(needsPassword("management_path")).toBe(true);
    expect(needsPassword("role")).toBe(false);
  });

  it("says a relation as a verb", () => {
    expect(relationVerb("backs_up_to")).toBe("backs up to");
    expect(relationVerb("some_new_kind")).toBe("some new kind");
  });
});

describe("what needs the owner", () => {
  it("proposes Domovoi's facts but never its readings of the platform", () => {
    expect(askOf(fact({ source: "inferred" }))).toBe("proposed");
    expect(askOf(fact({ source: "discovered", predicate: "host_platform" }))).toBeNull();
    expect(askOf(fact({ status: "superseded", source: "inferred" }))).toBeNull();
  });

  it("asks for a re-check only of the owner's own stale facts", () => {
    expect(askOf(fact({ status: "stale" }))).toBe("stale");
    expect(askOf(fact())).toBeNull();
    expect(rowTone(fact({ status: "retracted" }))).toBe("soft");
    expect(sourceLook("user").label).toBe("Yours");
  });

  it("groups a dispute's sides into one item and puts disputes first", () => {
    const items = needsItems([
      fact({ id: "a", status: "stale" }),
      fact({ id: "b", source: "inferred", predicate: "owner_note" }),
      fact({ id: "c", status: "disputed", predicate: "criticality", value: "warning" }),
      fact({
        id: "d",
        status: "disputed",
        source: "integration",
        predicate: "criticality",
        value: "critical",
      }),
    ]);
    expect(items.map((i) => [i.ask, i.facts.map((f) => f.id)])).toEqual([
      ["disputed", ["c", "d"]],
      ["proposed", ["b"]],
      ["stale", ["a"]],
    ]);
  });
});
