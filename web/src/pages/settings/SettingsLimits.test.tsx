import { cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { mockApi, renderAt } from "../incidents/testing";
import { SettingsPage } from "./SettingsPage";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const routes = [{ path: "/settings/:group?", element: <SettingsPage /> }];

function settings(values: Record<string, unknown>) {
  return {
    hub: { name: "domovoi", timezone: "UTC", bind: "127.0.0.1:7420", public_url: null },
    llm_primary: null,
    llm_secondary: null,
    triage: {
      enabled: false,
      concurrency: 2,
      per_hour_runs: 6,
      reserved_for_incidents: 2,
      monthly_budget_usd: null,
    },
    discord: null,
    telegram: null,
    webhooks: [],
    heartbeat: { configured: false, url: "[unset]", interval: null, failing: false },
    usage: { tokens_in: 0, tokens_out: 0, cost_usd: 0 },
    retention: { entries: [], backups_keep: 7, backups_keep_pre_migrate: 3 },
    editable: { revision: 1, values, fields: {}, issues: [], last_apply: null },
  };
}

function serve(values: Record<string, unknown> = {}) {
  return mockApi((path) => {
    if (path === "GET /api/v1/settings") return { body: settings(values) };
    if (path === "GET /api/v1/settings/schema") return { body: { properties: {} } };
    if (path === "GET /api/v1/advisories") return { body: [] };
    if (path === "GET /readyz") return { body: { ready: true, failing: [] } };
    if (path === "GET /api/v1/audit") return { body: { items: [], next_cursor: null } };
    return { status: 404, body: { error: "not_found", message: path, issues: [] } };
  });
}

describe("Settings limits", () => {
  it("triage limits stay visible while triage is off", async () => {
    serve({ triage: { enabled: false } });
    renderAt("/settings/models", routes);
    expect(await screen.findByLabelText(/Seconds per run/)).toBeEnabled();
    expect(screen.getByLabelText(/Monthly budget/)).toBeEnabled();
    expect(screen.getByText(/New incidents wait for you without a report/)).toBeInTheDocument();
  });

  it("operation budgets stay visible while investigating is off", async () => {
    serve({ orchestration: { enabled: false } });
    renderAt("/settings/work", routes);
    expect(await screen.findByLabelText(/Model turns per operation/)).toBeEnabled();
    expect(screen.getByText(/does not start work on incidents by itself/)).toBeInTheDocument();
  });

  it("one call at most shows for a CLI provider", async () => {
    serve({ llm: { primary: { kind: "cli" } } });
    renderAt("/settings/models", routes);
    expect(await screen.findAllByText("One call at most")).not.toHaveLength(0);
  });

  it("a hash naming a field opens its card and highlights the field", async () => {
    const scroll = vi.fn();
    const animate = vi.fn();
    Element.prototype.scrollIntoView = scroll;
    Element.prototype.animate = animate;
    window.matchMedia = ((query: string) => ({
      matches: true,
      media: query,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    })) as never;
    serve();
    renderAt("/settings#triage.per_run.seconds", routes);
    const input = await screen.findByLabelText(/Seconds per run/);
    await waitFor(() => expect(scroll).toHaveBeenCalled());
    const row = input.closest("[data-path]");
    expect(row).toHaveAttribute("data-path", "triage.per_run.seconds");
    expect(row?.closest("[aria-labelledby]")).toHaveAttribute("aria-labelledby", "settings-triage");
    expect(scroll.mock.contexts[0]).toBe(row);
    expect(animate.mock.contexts[0]).toBe(row);
    expect(input).toHaveFocus();
  });
});
