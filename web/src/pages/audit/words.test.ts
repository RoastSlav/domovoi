import { describe, expect, it } from "vitest";
import { byDay } from "./AuditList";
import { filterFrom, paramsFor, sinceOf } from "./queries";
import { hostIdOf, refOf, shortSubject } from "./refs";
import { fold, runSummary } from "./runs";
import { worstTone } from "./RunRow";
import { groupOf, parseDetail, sentence, toneOf, whoOf, type Row } from "./words";

function row(over: Partial<Row> = {}): Row {
  return {
    seq: 1,
    at: "2026-12-03T10:00:00Z",
    actor: "user:01a233e7-1e35-714e-b42b-8943015e0b62",
    kind: "policy.draft_saved",
    subject: "policy:p1",
    detail: "{}",
    detail_truncated: false,
    hash: "ab".repeat(32),
    ...over,
  };
}

describe("audit words", () => {
  it("reads tone from the verb, so unknown kinds still get the right colour", () => {
    expect(toneOf("execution.failed")).toBe("red");
    expect(toneOf("package.import_rejected")).toBe("red");
    expect(toneOf("future.thing_failed")).toBe("red");
    expect(toneOf("execution.expired")).toBe("ochre");
    expect(toneOf("execution.succeeded")).toBe("sage");
    expect(toneOf("backup.created")).toBe("sage");
    expect(toneOf("execution.approved")).toBe("blue");
    expect(toneOf("note.created")).toBe("soft");
    expect(toneOf("auth.login_failed")).toBe("red");
  });

  it("says who did it in words", () => {
    expect(whoOf("user:abc").name).toBe("You");
    expect(whoOf("chat:discord:9")).toMatchObject({ name: "You", part: "in Discord" });
    expect(whoOf("system:backups")).toMatchObject({ name: "Domovoi", part: "backups" });
    expect(whoOf("hub:known-condition").part).toBe("known condition");
  });

  it("gives every kind a sentence, known or not", () => {
    expect(sentence(row({ kind: "package.installed", detail: '{"package":"nginx"}' }))).toBe(
      "Installed nginx",
    );
    expect(sentence(row({ kind: "autonomy.paused", detail: '{"reason":"NAS work"}' }))).toBe(
      "Paused acting on its own: “NAS work”",
    );
    expect(sentence(row({ kind: "helper.attestation_revoked" }))).toBe(
      "Helper: attestation revoked",
    );
    expect(sentence(row({ kind: "brand.new_thing" }))).toBe("brand: new thing");
    expect(groupOf("knowledge.fact.asserted").label).toBe("Knowledge");
  });

  it("tolerates detail that is cut short or not an object", () => {
    expect(parseDetail('{"a":1')).toEqual({});
    expect(parseDetail("[1,2]")).toEqual({});
    expect(parseDetail("")).toEqual({});
  });
});

describe("what an entry is about", () => {
  it("finds the host in the subject, the detail, or a fact's subject", () => {
    expect(hostIdOf(row({ subject: "host:h1" }), {})).toBe("h1");
    expect(hostIdOf(row(), { host: "h2" })).toBe("h2");
    expect(hostIdOf(row(), { subject: "host:h3" })).toBe("h3");
    expect(hostIdOf(row(), {})).toBeNull();
  });

  it("links to where the thing lives", () => {
    expect(refOf(row({ subject: "execution:e1" }), { operation: "o1" })?.to).toBe("/operations/o1");
    expect(refOf(row({ subject: "incident:i1", kind: "incident.acked" }), {})?.to).toBe(
      "/incidents/i1",
    );
    expect(
      refOf(row({ kind: "package.installed" }), { package: "nginx", version: "1.2" })?.to,
    ).toBe("/packages/nginx/1.2");
    expect(refOf(row({ kind: "note.deleted", subject: "note:n1" }), {})).toBeNull();
    expect(shortSubject("policy:01a23946-a810-73e6-b3e0-6e96bd15273f")).toBe("policy 01a23946");
  });
});

describe("folding runs", () => {
  const placed = (kinds: string[], actor = "user:x") =>
    kinds.map((kind, n) => ({ row: row({ seq: 100 - n, kind, actor }), page: 0, n }));

  it("folds four or more look-alikes by the same actor, and leaves short runs alone", () => {
    const lines = fold([
      ...placed([
        "policy.draft_saved",
        "policy.draft_discarded",
        "policy.draft_saved",
        "policy.published",
      ]),
      ...placed(["note.created", "note.updated"]),
    ]);
    expect(lines.map((l) => l.kind)).toEqual(["run", "one", "one"]);
    const run = lines[0];
    expect(run?.kind === "run" && runSummary(run.items.map((i) => i.row))[0]).toEqual({
      text: "Saved the policy draft",
      count: 2,
    });
  });

  it("does not fold entries by different actors together", () => {
    const mixed = [
      ...placed(["policy.draft_saved", "policy.draft_saved"]),
      ...placed(["policy.draft_saved", "policy.draft_saved"], "chat:discord:1"),
    ];
    expect(fold(mixed).every((l) => l.kind === "one")).toBe(true);
  });

  it("shows a run in its most serious tone", () => {
    expect(worstTone(["soft", "sage", "red", "blue"])).toBe("red");
    expect(worstTone([])).toBe("soft");
  });
});

describe("filters in the address", () => {
  it("round-trips and drops unknown values", () => {
    const f = filterFrom(new URLSearchParams("q=nginx&who=domovoi&area=package&host=nas&when=7d"));
    expect(f).toEqual({ q: "nginx", who: "domovoi", group: "package", host: "nas", span: "7d" });
    expect(paramsFor(f).toString()).toBe("q=nginx&who=domovoi&area=package&host=nas&when=7d");
    expect(filterFrom(new URLSearchParams("who=robot&when=ever"))).toMatchObject({
      who: "",
      span: "",
    });
  });

  it("turns a span into the first instant it covers", () => {
    const now = Date.parse("2026-12-10T12:00:00Z");
    expect(sinceOf("", now)).toBeUndefined();
    expect(sinceOf("7d", now)).toBe("2026-12-03T12:00:00.000Z");
  });

  it("groups rows by local day in order", () => {
    const now = Date.now();
    const today = new Date(now).toISOString();
    const older = new Date(now - 3 * 86_400_000).toISOString();
    const days = byDay(
      [[row({ seq: 3, at: today }), row({ seq: 2, at: older })], [row({ seq: 1, at: older })]],
      now,
    );
    expect(days.map((d) => d.rows.length)).toEqual([1, 2]);
    expect(days[1]?.rows.map((r) => r.page)).toEqual([0, 1]);
  });
});
