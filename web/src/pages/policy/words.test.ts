import { describe, expect, it } from "vitest";
import type { Rule } from "./queries";
import {
  diffRules,
  groupByHost,
  newRuleId,
  ruleIdProblem,
  ruleSentence,
  sentenceText,
  touchesLock,
  type Names,
} from "./words";

const names: Names = {
  hosts: new Map([
    ["id-nas", "nas"],
    ["id-pi", "pi"],
  ]),
  contracts: new Map([["unit.restart", "Restart service"]]),
};

function rule(over: Partial<Rule> = {}): Rule {
  return {
    id: "r1",
    enabled: true,
    shadow: false,
    locked: false,
    host: { kind: "host", host_id: "id-nas" },
    capability: { kind: "contract", contract: "unit.restart" },
    targets: { kind: "exact", names: ["nginx.service"] },
    conditions: [],
    outcome: "allow",
    note: "",
    ...over,
  };
}

describe("rule sentences", () => {
  it("says what, where it applies and when, in plain words", () => {
    const s = ruleSentence(
      rule({
        conditions: [
          { kind: "time_window", start: "02:00", end: "06:00" },
          { kind: "max_rate", max_per_hour: 3 },
        ],
      }),
      names,
      "UTC",
      "Europe/Sofia",
    );
    expect(sentenceText(s)).toBe(
      "Restart service: nginx.service — does it on its own, only 04:00–08:00, at most 3 an hour.",
    );
  });

  it("names effects and unknown contracts without inventing words", () => {
    expect(
      sentenceText(
        ruleSentence(
          rule({
            capability: { kind: "effect", effect: "destructive" },
            outcome: "deny",
            targets: { kind: "any" },
          }),
          names,
        ),
      ),
    ).toBe("Anything destructive — never.");
    expect(
      ruleSentence(rule({ capability: { kind: "contract", contract: "x.y" } }), names).action,
    ).toBe("x.y");
  });
});

describe("grouping and diffs", () => {
  it("puts all hosts first, then hosts by name, locked rules leading", () => {
    const groups = groupByHost(
      [
        rule({ id: "a", host: { kind: "host", host_id: "id-pi" } }),
        rule({ id: "b", host: { kind: "all" } }),
        rule({ id: "c" }),
        rule({ id: "d", locked: true, outcome: "deny" }),
      ],
      names,
    );
    expect(groups.map((g) => g.name)).toEqual(["All hosts", "nas", "pi"]);
    expect(groups[1]?.rules.map((r) => r.id)).toEqual(["d", "c"]);
  });

  it("finds added, removed and changed rules, ignoring default fields", () => {
    const before = [
      rule({ id: "a" }),
      rule({ id: "b" }),
      { ...rule({ id: "c" }), conditions: undefined },
    ];
    const after = [rule({ id: "a", outcome: "deny" }), rule({ id: "c" }), rule({ id: "n" })];
    const diff = diffRules(before, after);
    expect(diff.added.map((r) => r.id)).toEqual(["n"]);
    expect(diff.removed.map((r) => r.id)).toEqual(["b"]);
    expect(diff.changed.map((c) => c.after.id)).toEqual(["a"]);
  });

  it("knows when a change touches a locked prohibition", () => {
    const lock = rule({ id: "l", locked: true, outcome: "deny" });
    expect(touchesLock([lock], [lock, rule()])).toBe(false);
    expect(touchesLock([lock], [])).toBe(true);
    expect(touchesLock([], [lock])).toBe(true);
  });
});

describe("rule ids", () => {
  it("makes an unused id the hub accepts", () => {
    const id = newRuleId(rule(), names, new Set(["allow-restart-service-nas"]));
    expect(id).toBe("allow-restart-service-nas-2");
    expect(ruleIdProblem(id)).toBeUndefined();
    expect(ruleIdProblem("-bad")).toBeDefined();
  });
});
