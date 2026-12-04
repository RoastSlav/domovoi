import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api, type Schemas } from "../../api/client";
import { host } from "../hosts/testing";
import { mockApi, renderAt } from "../incidents/testing";
import { PolicyPage } from "./PolicyPage";
import { PublishPage } from "./PublishPage";
import type { Rule } from "./queries";
import { utcClockToLocal } from "../../ui/localTimes";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const routes = [
  { path: "/policy", element: <PolicyPage /> },
  { path: "/policy/publish", element: <PublishPage /> },
];

const now = new Date().toISOString();

function rule(over: Partial<Rule> = {}): Rule {
  return {
    id: "allow-restart-web",
    enabled: true,
    shadow: false,
    locked: false,
    host: { kind: "host", host_id: "id-nas" },
    capability: { kind: "contract", contract: "unit.restart" },
    targets: { kind: "exact", names: ["nginx.service"] },
    conditions: [{ kind: "time_window", start: "02:00", end: "06:00" }],
    outcome: "allow",
    note: "",
    ...over,
  };
}

const lock = rule({
  id: "never-destructive",
  host: { kind: "all" },
  capability: { kind: "effect", effect: "destructive" },
  targets: { kind: "any" },
  conditions: [],
  outcome: "deny",
  locked: true,
});

function summary(number: number, rules: Rule[]): Schemas["VersionSummaryDto"] {
  return {
    number,
    published_at: now,
    published_by: "user:01a233e7-1e35-714e-b42b-8943015e0b62",
    rule_count: rules.length,
    locked_count: rules.filter((r) => r.locked).length,
    rules_hash: "h",
  } as Schemas["VersionSummaryDto"];
}

type Hub = {
  active?: Rule[];
  draft?: Rule[] | null;
  autonomy?: Partial<Schemas["AutonomyDto"]> | "absent";
  preview?: Partial<Schemas["PreviewDto"]>;
};

/** A hub with nas, the given active rules, draft and autonomy state. */
function hub({ active = [lock, rule()], draft = null, autonomy = {}, preview = {} }: Hub = {}) {
  return mockApi((path, init) => {
    const body = (init as { body?: unknown } | undefined)?.body;
    if (path === "GET /api/v1/hosts") return { body: [host("nas")] };
    if (path === "GET /api/v1/hosts/{name}/capabilities")
      return {
        body: {
          host: "nas",
          entries: [
            {
              contract: "unit.restart",
              title: "Restart service",
              category: "unit.lifecycle",
              effect: "mutate",
              target_kind: "unit",
            },
          ],
        },
      };
    if (path === "GET /api/v1/policy")
      return {
        body: {
          shadow_enabled: false,
          time_window_zone: "UTC",
          active: summary(1, active),
          draft: draft
            ? { revision: 3, based_on: 1, locked_count: 0, rule_count: draft.length }
            : null,
          shadow: {
            total_evaluated: 0,
            total_skipped: 0,
            total_unevaluable: 0,
            last_24h: {
              total: 0,
              by_status: {},
              by_enforced_outcome: {},
              degraded: 0,
              differing: 0,
            },
          },
          notes: ["Package installs are standalone jobs and are never evaluated by policy."],
        },
      };
    if (path === "GET /api/v1/policy/autonomy")
      return autonomy === "absent"
        ? { status: 503, body: { error: "unavailable", message: "not set up" } }
        : { body: { paused: false, suspended_rules: [], ...autonomy } };
    if (path === "GET /api/v1/policy/versions/{number}")
      return { body: { summary: summary(1, active), rules: active, acknowledgements: [] } };
    if (path === "GET /api/v1/policy/versions") return { body: { items: [summary(1, active)] } };
    if (path === "GET /api/v1/policy/draft")
      return draft
        ? {
            body: {
              revision: 3,
              based_on: 1,
              rules: draft,
              rules_hash: "d",
              updated_at: now,
              updated_by: "user:x",
            },
          }
        : { status: 404, body: { error: "not_found", message: "not found" } };
    if (path === "POST /api/v1/policy/preview")
      return {
        body: {
          base_number: 1,
          blocking: [],
          locked_changes: [],
          notes: [],
          preview_hash: "ph",
          rules_hash: "rh",
          validation: [],
          report: { blocked: false, findings: [] },
          simulation: {
            evaluated: 0,
            same: 0,
            changed: 0,
            not_replayable: 0,
            newly_allowed: 0,
            newly_denied: 0,
            newly_requires_approval: 0,
          },
          ...preview,
        },
      };
    if (path === "PUT /api/v1/policy/draft")
      return {
        body: {
          draft: { revision: 4, rules: (body as { rules: Rule[] }).rules },
          locked_changes: [],
        },
      };
    if (path === "POST /api/v1/policy/draft/publish")
      return { body: { version: summary(2, draft ?? []), acknowledged: [], locked_changes: [] } };
    if (path.startsWith("POST /api/v1/policy/autonomy/"))
      return { body: { paused: path.endsWith("pause"), suspended_rules: [] } };
    return { body: {} };
  });
}

describe("PolicyPage", () => {
  it("lists each rule under its host in columns: verdict, what it covers, when, its name", async () => {
    hub();
    const { container } = renderAt("/policy", routes);
    const rules = await screen.findByRole("region", { name: "Rules in version 1" });
    const nas = within(rules).getByRole("region", { name: "nas" });
    const row = within(nas).getByText("allow-restart-web").closest("li") as HTMLElement;
    expect(row).toHaveTextContent("On its own");
    expect(row).toHaveTextContent("Restart servicenginx.service");
    expect(within(row).getByRole("list", { name: "Only when" })).toHaveTextContent(
      `Only ${utcClockToLocal("02:00")}–${utcClockToLocal("06:00")}`,
    );
    const lock = within(rules).getByRole("region", { name: "All hosts" });
    expect(lock).toHaveTextContent("Never, locked");
    expect(lock).toHaveTextContent("Anything destructive");
    expect(within(lock).getByRole("list", { name: "Only when" })).toHaveTextContent("Always");
    expect(screen.getByText("Acting on its own")).toBeInTheDocument();
    expect(screen.getByText(/by you/)).toHaveTextContent(/published .* by you · 2 rules, 1 locked/);
    const results = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
    expect(results.violations).toEqual([]);
  });

  it("pauses with a reason and no password, and resumes only with the password", async () => {
    const calls = hub();
    renderAt("/policy", routes);
    await userEvent.click(await screen.findByRole("button", { name: "Pause…" }));
    await userEvent.type(screen.getByLabelText("Why"), "Working on the NAS");
    await userEvent.click(screen.getByRole("button", { name: "Pause" }));
    await waitFor(() =>
      expect(calls.post).toHaveBeenCalledWith("/api/v1/policy/autonomy/pause", {
        body: { reason: "Working on the NAS" },
      }),
    );
    cleanup();
    hub({
      autonomy: {
        paused: true,
        paused_by: "user:01a233e7-1e35-714e-b42b-8943015e0b62",
        reason: "Working on the NAS",
      },
    });
    renderAt("/policy", routes);
    expect(await screen.findByText(/Nothing runs unattended/)).toHaveTextContent("by you");
    await userEvent.click(screen.getByRole("button", { name: "Resume…" }));
    const resume = screen.getByRole("button", { name: "Resume" });
    expect(resume).toBeDisabled();
    await userEvent.type(screen.getByLabelText("Your password"), "pw");
    await userEvent.click(resume);
    await waitFor(() =>
      expect(vi.mocked(api.POST)).toHaveBeenCalledWith("/api/v1/policy/autonomy/resume", {
        body: { password: "pw" },
      }),
    );
  });

  it("says plainly when the hub runs no unattended work", async () => {
    hub({ autonomy: "absent" });
    renderAt("/policy", routes);
    expect(await screen.findByText("Asks you for everything")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Pause…" })).not.toBeInTheDocument();
  });

  it("marks new rules in the draft and removes an ordinary one at once", async () => {
    const extra = rule({ id: "ask-nas", outcome: "require_approval", conditions: [] });
    const calls = hub({ draft: [lock, rule(), extra] });
    renderAt("/policy?tab=draft", routes);
    const list = await screen.findByRole("region", { name: "Rules in revision 3" });
    const row = within(list).getByText("ask-nas").closest("li") as HTMLElement;
    expect(within(row).getByText("New")).toBeInTheDocument();
    await userEvent.click(within(row).getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(calls.put).toHaveBeenCalled());
    const sent = (calls.put.mock.calls[0]?.[1] as { body: Schemas["SaveDraftRequest"] }).body;
    expect(sent.rules.map((r) => r.id)).toEqual(["never-destructive", "allow-restart-web"]);
    expect(sent.base_revision).toBe(3);
    expect(sent.password).toBeNull();
  });

  it("accepts target names split by spaces or commas and saves only clean names", async () => {
    const calls = hub({ draft: [lock, rule()] });
    renderAt("/policy?tab=draft", routes);
    const list = await screen.findByRole("region", { name: "Rules in revision 3" });
    const row = within(list).getByText("allow-restart-web").closest("li") as HTMLElement;
    await userEvent.click(within(row).getByRole("button", { name: "Edit" }));
    const field = await screen.findByLabelText("Only these");
    await userEvent.clear(field);
    await userEvent.type(field, "nginx.service  caddy.service,");
    expect(field).toHaveValue("nginx.service  caddy.service,");
    await userEvent.click(screen.getByRole("button", { name: "Save rule" }));
    await waitFor(() => expect(calls.put).toHaveBeenCalled());
    const sent = (calls.put.mock.calls[0]?.[1] as { body: Schemas["SaveDraftRequest"] }).body;
    expect(sent.rules.find((r) => r.id === "allow-restart-web")?.targets).toEqual({
      kind: "exact",
      names: ["nginx.service", "caddy.service"],
    });
  });

  it("asks for the password before a locked prohibition is removed, and sends the preview's hash", async () => {
    const calls = hub({
      draft: [lock, rule()],
      preview: { locked_changes: [{ rule: "never-destructive", change: "removed" }] },
    });
    renderAt("/policy?tab=draft", routes);
    const list = await screen.findByRole("region", { name: "Rules in revision 3" });
    const row = within(list).getByText("never-destructive").closest("li") as HTMLElement;
    await userEvent.click(within(row).getByRole("button", { name: "Remove…" }));
    await userEvent.type(screen.getByLabelText("Your password"), "pw");
    await userEvent.click(screen.getByRole("button", { name: "Remove prohibition" }));
    await waitFor(() => expect(calls.put).toHaveBeenCalled());
    const sent = (calls.put.mock.calls[0]?.[1] as { body: Schemas["SaveDraftRequest"] }).body;
    expect(sent).toMatchObject({ password: "pw", preview_hash: "ph", base_revision: 3 });
  });
});

describe("PublishPage", () => {
  it("walks changes, a finding to acknowledge, the replay and the password, then says what is in force", async () => {
    const calls = hub({
      draft: [lock, rule(), rule({ id: "ask-nas", outcome: "require_approval", conditions: [] })],
      preview: {
        blocking: ["k1"],
        report: {
          blocked: true,
          findings: [
            {
              key: "k1",
              kind: "equal_scope_conflict",
              first: "allow-restart-web",
              second: "ask-nas",
              note: "These disagree.",
              requires_acknowledgement: true,
              resolution: "deny",
              shadow: false,
            },
          ],
        },
        simulation: {
          evaluated: 20,
          same: 18,
          changed: 2,
          not_replayable: 0,
          newly_allowed: 0,
          newly_denied: 2,
          newly_requires_approval: 0,
        },
      },
    });
    renderAt("/policy/publish", routes);
    expect(await screen.findByRole("list", { name: "Changed rules" })).toHaveTextContent("ask-nas");
    await userEvent.click(screen.getByRole("button", { name: "Continue to the review" }));
    const next = screen.getByRole("button", { name: "Continue to the replay" });
    expect(next).toBeDisabled();
    expect(screen.getByText(/It comes out as: never/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("checkbox", { name: /publish anyway/ }));
    await userEvent.click(next);
    expect(screen.getByText(/2 would now never run/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Continue to publish" }));
    await userEvent.type(screen.getByLabelText("Your password"), "pw");
    await userEvent.click(screen.getByRole("button", { name: "Publish version 2" }));
    await waitFor(() =>
      expect(calls.post).toHaveBeenCalledWith("/api/v1/policy/draft/publish", {
        body: { revision: 3, preview_hash: "ph", acknowledged: ["k1"], password: "pw" },
      }),
    );
    expect(
      await screen.findByRole("heading", { name: "Version 2 is in force" }),
    ).toBeInTheDocument();
  });
});
