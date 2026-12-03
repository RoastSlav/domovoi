import { describe, expect, it } from "vitest";
import { incident } from "./testing";
import { needsAction, verdictLook } from "./tone";

describe("an open incident with no verdict", () => {
  it("waits for triage when it is a warning, as on Home", () => {
    const warning = incident({ verdict: null, severity: "warning" });
    expect(needsAction(warning)).toBe(false);
    expect(verdictLook(warning)).toMatchObject({ label: "Not looked at yet", tone: "ochre" });
  });

  it("needs the owner when it is critical", () => {
    const critical = incident({ verdict: null, severity: "critical" });
    expect(needsAction(critical)).toBe(true);
    expect(verdictLook(critical)).toMatchObject({ label: "Needs a look", tone: "red" });
  });
});

describe("an open incident with a verdict", () => {
  it("needs the owner when the verdict asks for action", () => {
    expect(needsAction(incident({ verdict: "ACTION_NEEDED", severity: "warning" }))).toBe(true);
  });

  it("does not need the owner while it is only watched", () => {
    expect(needsAction(incident({ verdict: "MONITOR", severity: "critical" }))).toBe(false);
  });
});
