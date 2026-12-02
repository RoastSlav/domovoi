import { describe, expect, it } from "vitest";
import { enrollSteps } from "./enroll";
import { invite } from "./testing";

describe("the enroll commands", () => {
  it("installs and enrolls a fresh machine in one line, with the token in the environment", () => {
    const [step] = enrollSteps(invite("nas"), "nas", "fresh");
    expect(step!.command).toContain(
      "sudo DOMOVOI_ENROLL_TOKEN=tok-secret-123 sh -s -- --role agent",
    );
    expect(step!.command).toContain("--hub wss://hub.lan:7421/ --fingerprint 2E:52:B0 --name nas");
    expect(step!.command).not.toContain("--token");
  });

  it("enrolls an installed agent with the hub's own command, then starts it", () => {
    const steps = enrollSteps(invite("nas"), "nas", "installed");
    expect(steps.map((s) => s.command)).toEqual([
      `sudo ${invite("nas").command}`,
      "sudo systemctl enable --now domovoi-agent",
    ]);
  });

  it("enrolls a container agent through Compose", () => {
    const steps = enrollSteps(invite("nas"), "nas", "container");
    expect(steps).toHaveLength(3);
    expect(steps[1]!.command).toMatch(/^docker compose -f agent\.yml run --rm agent agent enroll /);
    expect(steps[2]!.command).toBe("docker compose -f agent.yml up -d");
  });
});
