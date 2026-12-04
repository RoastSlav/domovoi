import { describe, expect, it } from "vitest";
import { advisoryLink } from "./advisoryLink";

const op = "01a241b4-3f8d-76a0-80a5-729d4ca894d1";

describe("advisoryLink", () => {
  it("opens the operation a dead task belonged to", () => {
    const detail = `call_model on operation:${op}: attempt limit reached (after 3 attempts)`;
    expect(advisoryLink({ kind: "effect_dead", detail }, null)).toBe(`/operations/${op}`);
  });

  it("opens the settings card that fixes a hub finding, and the host for a host finding", () => {
    expect(advisoryLink({ kind: "heartbeat_missing", detail: "" }, null)).toBe(
      "/settings/sources#heartbeat",
    );
    expect(advisoryLink({ kind: "agent_outdated", detail: "" }, "tyron")).toBe("/hosts/tyron");
    expect(advisoryLink({ kind: "something_new", detail: "" }, null)).toBe("/settings");
  });
});
