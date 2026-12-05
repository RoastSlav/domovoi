/** Test helpers for this area: a mocked client, fixtures and a router with a fresh query client. */
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render } from "@testing-library/react";
import type { ReactNode } from "react";
import { MemoryRouter, Route, Routes } from "react-router";
import { vi, type MockInstance } from "vitest";
import { api, type Schemas } from "../../api/client";

type Reply = { status?: number; body?: unknown };
type Handler = (path: string, init?: unknown) => Reply | Promise<Reply>;

function respond({ status = 200, body }: Reply) {
  const ok = status >= 200 && status < 300;
  return {
    data: ok ? body : undefined,
    error: ok ? undefined : body,
    response: new Response(null, { status }),
  };
}

/** Routes every GET, POST, PUT and DELETE through `handler`, which answers by "METHOD path". */
export function mockApi(handler: Handler) {
  const get = vi
    .spyOn(api, "GET")
    .mockImplementation((async (path: string, init?: unknown) =>
      respond(await handler(`GET ${path}`, init))) as never);
  const post = vi
    .spyOn(api, "POST")
    .mockImplementation((async (path: string, init?: unknown) =>
      respond(await handler(`POST ${path}`, init))) as never);
  const put = vi
    .spyOn(api, "PUT")
    .mockImplementation((async (path: string, init?: unknown) =>
      respond(await handler(`PUT ${path}`, init))) as never);
  const del = vi
    .spyOn(api, "DELETE")
    .mockImplementation((async (path: string, init?: unknown) =>
      respond(await handler(`DELETE ${path}`, init))) as never);
  type Call = MockInstance<(path: string, init?: unknown) => unknown>;
  return {
    get: get as unknown as Call,
    post: post as unknown as Call,
    put: put as unknown as Call,
    del: del as unknown as Call,
  };
}

/** Renders `element` at `path` inside a router and a query client that does not retry. */
export function renderAt(path: string, routes: Array<{ path: string; element: ReactNode }>) {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, refetchInterval: false } },
  });
  return render(
    <QueryClientProvider client={client}>
      <MemoryRouter initialEntries={[path]}>
        <Routes>
          {routes.map((r) => (
            <Route key={r.path} path={r.path} element={r.element} />
          ))}
        </Routes>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

const now = new Date().toISOString();

/** An open incident needing action, overridable per test. */
export function incident(
  over: Partial<Schemas["IncidentSummary"]> = {},
): Schemas["IncidentSummary"] {
  return {
    id: "inc-1",
    host_id: "host-1",
    check: "disk.usage",
    target: "/var",
    title: "Disk /var is 93% full",
    status: "open",
    severity: "warning",
    verdict: "ACTION_NEEDED",
    opened_at: now,
    last_firing_at: now,
    occurrences: 4,
    first_scan: false,
    confirm_runs_seen: 2,
    confirm_runs_needed: 2,
    ...over,
  };
}

/** One host named `kuker`. */
export const hosts = [{ id: "host-1", name: "kuker" }];

/** A full incident detail around `summary`. */
export function detail(
  summary: Schemas["IncidentSummary"] = incident(),
  over: Partial<Schemas["IncidentDetail"]> = {},
): Schemas["IncidentDetail"] {
  return {
    as_of_seq: 1,
    host: "kuker",
    incident: summary,
    card: {
      badge: "Needs action",
      headline: "The /var disk is filling up",
      bullets: ["Journal logs grew by 4 GB today"],
      next_step: "Vacuum the journal to 500 MB",
      resolved: false,
    },
    report: null,
    triage: null,
    timeline: [{ at: now, kind: "incident.created", summary: "disk.usage fired at 93%" }],
    operations: [],
    tools_used: [],
    links: { affected: [], by_relation: false },
    ...over,
  };
}
