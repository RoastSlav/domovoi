/** Test helpers for the Operator area: canned hub answers, a fake event stream and a render wrapper. */
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render } from "@testing-library/react";
import type { ReactNode } from "react";
import { MemoryRouter, Route, Routes } from "react-router";
import { vi } from "vitest";
import type { Schemas } from "../../api/client";

type Reply = { data?: unknown; error?: unknown; response: Response };

/** A successful answer from the typed client. */
export function ok(data: unknown, status = 200): Promise<Reply> {
  return Promise.resolve({ data, response: new Response(null, { status }) });
}

/** A failed answer from the typed client, with the hub's error body. */
export function fail(status: number, error: string, message: string): Promise<Reply> {
  return Promise.resolve({ error: { error, message }, response: new Response(null, { status }) });
}

/** A stand-in for the browser's EventSource that tests drive by hand. */
export class FakeEventSource {
  static instances: FakeEventSource[] = [];
  listeners = new Map<string, Array<(event: MessageEvent<string>) => void>>();
  closed = false;
  constructor(readonly url: string) {
    FakeEventSource.instances.push(this);
  }
  addEventListener(name: string, listener: (event: MessageEvent<string>) => void) {
    this.listeners.set(name, [...(this.listeners.get(name) ?? []), listener]);
  }
  close() {
    this.closed = true;
  }
  /** Delivers one frame to the page. */
  emit(name: string, data: unknown) {
    const event = new MessageEvent<string>(name, { data: JSON.stringify(data) });
    for (const listener of this.listeners.get(name) ?? []) {
      listener(event);
    }
  }
}

export const CONVERSATION = "0190a0a0-0000-7000-8000-0000000000c1";
export const TURN = "0190a0a0-0000-7000-8000-0000000000c2";

/** A summary in host scope. */
export function summary(
  over: Partial<Schemas["ConversationSummaryDto"]> = {},
): Schemas["ConversationSummaryDto"] {
  return {
    id: CONVERSATION,
    title: "Why did nginx restart?",
    scope: { kind: "host", host_id: "h1", host_name: "nas" },
    operation_id: null,
    message_count: 2,
    created_at: new Date(Date.now() - 3_600_000).toISOString(),
    updated_at: new Date(Date.now() - 18 * 60_000).toISOString(),
    version: 1,
    ...over,
  };
}

/** A message; an answer by default. */
export function message(over: Partial<Schemas["MessageDto"]> = {}): Schemas["MessageDto"] {
  return {
    id: "m2",
    ordinal: 2,
    role: "assistant",
    status: "complete",
    text: "nginx restarted twice after an out-of-memory kill.",
    tools: [],
    turn: TURN,
    created_at: new Date(Date.now() - 18 * 60_000).toISOString(),
    completed_at: new Date(Date.now() - 17 * 60_000).toISOString(),
    failure: null,
    failure_detail: null,
    ...over,
  };
}

/** A conversation with messages. */
export function detail(
  messages: Schemas["MessageDto"][],
  over: Partial<Schemas["ConversationDetailDto"]> = {},
): Schemas["ConversationDetailDto"] {
  return { ...summary(), messages, turn_in_progress: null, as_of_seq: 10, ...over };
}

/** A host as `GET /api/v1/hosts` lists it. */
export function host(name: string, connected = true): Schemas["HostDto"] {
  return {
    id: `id-${name}`,
    name,
    connected,
    agent_enrolled: true,
    first_scan_waiting: 0,
    hub_protocol: "1.1",
    kind: "remote",
    open_incidents: 0,
    outdated: false,
    protocol_state: "compatible",
  } as Schemas["HostDto"];
}

/** The line the hub appends when an answer made no reads. */
export const NO_READS =
  "No tool ran for this answer. It comes from what Domovoi already had (earlier drafts, notes and the overview), not from reading the host now.";

/** Hosts list and the `nas` host detail. */
export function hostRoutes() {
  return {
    "/api/v1/hosts": () => ok([host("nas"), host("pi", false)]),
    "/api/v1/hosts/{name}": () =>
      ok({
        host: host("nas"),
        facts: [{ key: "load", label: "Load", value: "0.4", observed_at: "2026-11-29T10:00:00Z" }],
        retired_facts: [],
      }),
  };
}

/** Routes the mocked client's calls by path. */
export function routeCalls(
  mock: ReturnType<typeof vi.fn>,
  routes: Record<
    string,
    (options?: { params?: { path?: Record<string, string> } }) => Promise<Reply>
  >,
) {
  mock.mockImplementation(
    (path: string, options?: { params?: { path?: Record<string, string> } }) => {
      const handler = routes[path];
      return handler ? handler(options) : new Promise(() => {});
    },
  );
}

/** Renders `ui` inside a router at `path`, with a fresh query client. */
export function renderAt(ui: ReactNode, path: string) {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, refetchInterval: false, staleTime: 0 } },
  });
  return render(
    <QueryClientProvider client={client}>
      <MemoryRouter initialEntries={[path]}>
        <Routes>
          <Route path="/operator" element={ui} />
          <Route path="/operator/:id" element={ui} />
          <Route path="*" element={ui} />
        </Routes>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}
