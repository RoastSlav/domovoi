import { describe, expect, it } from "vitest";
import { buildAttention } from "./items";
import { incident } from "./testing";

describe("buildAttention", () => {
  it("lists an incident that follows its cause under the cause, not on its own", () => {
    const gpu = incident("inc-gpu", "warning", { title: "GPU driver unit failed" });
    const plex = incident("inc-plex", "warning", { title: "Plex is down", follows: "inc-gpu" });
    const items = buildAttention({
      operations: [],
      hosts: [],
      incidents: [gpu, plex],
      advisories: [],
      details: new Map(),
    });
    const incidents = items.filter((item) => item.key.startsWith("inc:"));
    expect(incidents.map((item) => item.key)).toEqual(["inc:inc-gpu"]);
    expect(incidents[0]?.why).toContain("Also affecting: Plex is down");
  });
});
