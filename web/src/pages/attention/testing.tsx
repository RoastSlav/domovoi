/** Test helpers for Home and Attention: a fake hub behind the mocked `api` and a render wrapper. */
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render } from "@testing-library/react";
import type { ReactElement } from "react";
import { MemoryRouter, Route, Routes, useLocation } from "react-router";
import { vi } from "vitest";
import type { Schemas } from "../../api/client";

/** What a path answers: data, an HTTP error status, or `"never"` to stay loading. */
export type Answer = object | string | number | boolean | null;

/** The query a fake route was called with. */
export type Query = { status?: string; group?: string; limit?: number };

/** The routes the fake hub answers; unknown paths answer an empty list or an empty page. */
export type FakeHub = Record<string, Answer | ((query: Query) => Answer)>;

function respond(answer: Answer) {
  if (answer === "never") return new Promise(() => {});
  if (answer && typeof answer === "object" && "status" in answer && !Array.isArray(answer)) {
    const status = (answer as { status: number }).status;
    return Promise.resolve({
      error: { error: "internal", message: "The hub broke" },
      response: { ok: false, status, statusText: "error" },
    });
  }
  return Promise.resolve({ data: answer, response: { ok: true, status: 200 } });
}

/** Points the mocked client at a fake hub. */
export function serve(api: { GET: unknown; POST: unknown }, hub: FakeHub) {
  const handler =
    (method: string) =>
    (path: string, options?: { params?: { query?: Query } }): Promise<unknown> => {
      const entry = hub[`${method} ${path}`] ?? hub[path];
      const paged = /operations$|incidents$|audit$/.test(path);
      const answer =
        typeof entry === "function"
          ? entry(options?.params?.query ?? {})
          : (entry ?? (paged ? page([]) : []));
      return respond(answer);
    };
  vi.mocked(api.GET as (...args: unknown[]) => unknown).mockImplementation(
    handler("GET") as (...args: unknown[]) => unknown,
  );
  vi.mocked(api.POST as (...args: unknown[]) => unknown).mockImplementation(
    handler("POST") as (...args: unknown[]) => unknown,
  );
}

function Where() {
  return <p data-testid="where">{useLocation().pathname}</p>;
}

/** Renders a page at `/` with a fresh query client and a route echo for navigation checks. */
export function renderPage(page: ReactElement, path = "/") {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, refetchInterval: false } },
  });
  return render(
    <QueryClientProvider client={client}>
      <MemoryRouter initialEntries={[path]}>
        <Routes>
          <Route path={path.split("?")[0]} element={page} />
          <Route path="*" element={<Where />} />
        </Routes>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

const minutes = (n: number) => new Date(Date.now() + n * 60_000).toISOString();

/** A host as the hub lists it. */
export function host(name: string, extra: Partial<Schemas["HostDto"]> = {}): Schemas["HostDto"] {
  return {
    id: `id-${name}`,
    name,
    kind: "remote",
    icon: "server",
    icon_choice: null,
    agent_enrolled: true,
    connected: true,
    connected_since: minutes(-600),
    first_scan_waiting: 0,
    hub_protocol: "1.1",
    open_incidents: 0,
    outdated: false,
    protocol_state: "compatible",
    version: "0.9.4",
    ...extra,
  };
}

/** An operation summary. */
export function operation(
  id: string,
  status: string,
  extra: Partial<Schemas["OperationSummaryDto"]> = {},
): Schemas["OperationSummaryDto"] {
  return {
    id,
    status,
    kind: "investigate",
    goal: `Goal of ${id}`,
    cycle: 1,
    hosts: ["id-nas"],
    incidents: [],
    waiting_for: [],
    created_at: minutes(-30),
    updated_at: minutes(-20),
    ...extra,
  };
}

/** An incident summary. */
export function incident(
  id: string,
  severity: string,
  extra: Partial<Schemas["IncidentSummary"]> = {},
): Schemas["IncidentSummary"] {
  return {
    id,
    severity,
    status: "open",
    check: "disk.free",
    title: `Incident ${id}`,
    host_id: "id-tyron",
    confirm_runs_needed: 2,
    confirm_runs_seen: 0,
    first_scan: false,
    occurrences: 3,
    opened_at: minutes(-18),
    last_firing_at: minutes(-2),
    verdict: "ACTION_NEEDED",
    ...extra,
  };
}

/** An operation detail whose one execution waits for approval until `expiresIn` minutes. */
export function approvalDetail(op: Schemas["OperationSummaryDto"], expiresIn: number) {
  return {
    as_of_seq: 1,
    operation: op,
    executions: [{ state: "awaiting_approval", expires_at: minutes(expiresIn), step: "s1" }],
    trace: { steps: [] },
  };
}

/** A page of items as list endpoints answer. */
export function page<T>(items: T[]) {
  return { items, as_of_seq: 1, next_cursor: null };
}

export { minutes };
