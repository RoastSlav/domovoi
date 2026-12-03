import { describe, expect, it } from "vitest";
import { approveBody, gateOf, missing } from "./approvalGate";
import { execution } from "./testing";

const none = { typed: "", password: "", acknowledged: false };

describe("what an approval asks for", () => {
  it("asks nothing more for a skill that reads or writes", () => {
    const gate = gateOf(execution({ risk: "write" }));
    expect(gate).toEqual({ kind: "plain" });
    expect(missing(gate, none)).toBeUndefined();
    expect(approveBody(execution(), gate, none)).toMatchObject({
      confirm_text: null,
      password: null,
    });
  });

  it("asks for the skill's name for a destructive skill or one no longer on the host", () => {
    for (const risk of ["destructive", null]) {
      const gate = gateOf(execution({ risk, contract: "skill.prune_images" }));
      expect(gate).toEqual({ kind: "typed", expect: "prune_images" });
      expect(missing(gate, { ...none, typed: "prune" })).toMatch(/skill's name/);
      expect(missing(gate, { ...none, typed: "prune_images" })).toBeUndefined();
    }
  });

  it("asks for the container's name and the password for a restart", () => {
    const restart = execution({ contract: "container.restart", args: { container: "plex" } });
    const gate = gateOf(restart);
    expect(gate).toEqual({ kind: "restart", expect: "plex" });
    expect(missing(gate, { ...none, typed: "plex" })).toBe("Enter your password.");
    const entered = { ...none, typed: "plex", password: "secret" };
    expect(missing(gate, entered)).toBeUndefined();
    expect(approveBody(restart, gate, entered)).toMatchObject({
      confirm_text: "plex",
      password: "secret",
    });
  });

  it("asks a block to acknowledge unprotected paths when coverage is not verified", () => {
    const block = execution({ contract: "firewall.block_source", args: { source: "10.0.0.9" } });
    const gate = gateOf(block, {
      phase: "proposed",
      source: "10.0.0.9/32",
      ttl_s: 3600,
      assurance: "unverified",
      reason: "key_not_pinned",
      unprotected_paths: ["ssh from 192.168.1.0/24"],
    });
    expect(gate.kind).toBe("block");
    const typed = { ...none, typed: "10.0.0.9/32", password: "secret" };
    expect(missing(gate, typed)).toMatch(/unprotected/);
    expect(approveBody(block, gate, { ...typed, acknowledged: true })).toMatchObject({
      confirm_text: "10.0.0.9/32",
      unverified_acknowledged: true,
    });
  });

  it("always sends the full plan hash the person was shown", () => {
    const shown = execution();
    expect(approveBody(shown, gateOf(shown), none).plan_hash).toHaveLength(64);
  });
});
