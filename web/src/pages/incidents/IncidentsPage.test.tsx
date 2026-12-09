import { cleanup, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { IncidentsPage } from "./IncidentsPage";
import { hosts, incident, mockApi, renderAt } from "./testing";

const routes = [{ path: "/incidents", element: <IncidentsPage /> }];

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function listWith(items: unknown[], next: string | null = null) {
  return (path: string) => {
    if (path === "GET /api/v1/hosts") return { body: hosts };
    return { body: { as_of_seq: 1, items, next_cursor: next } };
  };
}

describe("IncidentsPage", () => {
  it("shows loading while the list is on its way", () => {
    mockApi(() => new Promise(() => {}));
    renderAt("/incidents", routes);
    expect(screen.getByRole("status")).toHaveTextContent("Loading incidents");
  });

  it("asks the hub for the needs-action group by default", async () => {
    const { get } = mockApi(listWith([incident()]));
    renderAt("/incidents", routes);
    await screen.findByText("Disk /var is 93% full");
    const call = get.mock.calls.find(([p]) => p === "/api/v1/incidents");
    expect(call?.[1]).toMatchObject({ params: { query: { group: "needs_action" } } });
  });

  it("shows a failed load as an error with a retry, never as an empty list", async () => {
    mockApi((path) =>
      path === "GET /api/v1/hosts"
        ? { body: hosts }
        : { status: 500, body: { error: "internal", message: "The store is unwritable." } },
    );
    renderAt("/incidents", routes);
    expect(await screen.findByRole("alert")).toHaveTextContent("The store is unwritable.");
    expect(screen.getByRole("button", { name: "Try again" })).toBeInTheDocument();
    expect(screen.queryByText("Nothing needs action")).not.toBeInTheDocument();
  });

  it("says nothing needs action and offers the Watching tab when empty", async () => {
    mockApi(listWith([]));
    renderAt("/incidents", routes);
    expect(await screen.findByText("Nothing needs action")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /being watched/ })).toHaveAttribute(
      "href",
      "/incidents?tab=watching",
    );
  });

  it("lists rows with verdict, host, state and a link to the incident", async () => {
    mockApi(
      listWith(
        [
          incident(),
          incident({
            id: "inc-2",
            title: "nginx restarted",
            status: "muted",
            verdict: "MONITOR",
            muted_until: "2026-11-29T14:00:00Z",
          }),
          incident({
            id: "inc-3",
            title: "ssh login",
            status: "pending",
            verdict: null,
            confirm_runs_seen: 1,
            confirm_runs_needed: 3,
          }),
        ],
        "next",
      ),
    );
    renderAt("/incidents?tab=all", routes);
    const link = await screen.findByRole("link", { name: "Disk /var is 93% full" });
    expect(link).toHaveAttribute("href", "/incidents/inc-1");
    const table = within(screen.getByRole("table"));
    expect(table.getAllByText("kuker")).toHaveLength(3);
    expect(table.getByText("Needs action")).toBeInTheDocument();
    expect(screen.getByText(/^Muted until/)).toBeInTheDocument();
    expect(screen.getByText("Confirming, 1 of 3 runs")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Load more" })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "All" })).toHaveAttribute("aria-current", "page");
  });

  it("says which cause an incident follows, instead of a verdict it was never meant to get", async () => {
    const gpu = incident({ id: "inc-gpu", title: "GPU unit failed", verdict: null });
    const plex = incident({
      id: "inc-plex",
      title: "Plex is down",
      verdict: null,
      follows: "inc-gpu",
    });
    mockApi(listWith([gpu, plex]));
    renderAt("/incidents?tab=all", routes);
    const row = (await screen.findByText("Plex is down")).closest("tr");
    if (!row) throw new Error("no row");
    expect(within(row).getByText("Follows its cause")).toBeInTheDocument();
    expect(within(row).getByRole("link", { name: "GPU unit failed" })).toHaveAttribute(
      "href",
      "/incidents/inc-gpu",
    );
  });
});

describe("first-scan findings", () => {
  const finding = (id: string, title: string, waiting: boolean) => ({
    class: "real",
    waiting,
    decision: waiting ? null : "expected",
    incident: incident({ id, title, first_scan: true }),
  });

  it("lists only the host's undecided first-scan findings, from the review endpoint", async () => {
    const { get } = mockApi((path) => {
      if (path === "GET /api/v1/hosts") return { body: hosts };
      if (path === "GET /api/v1/hosts/{name}/first-scan")
        return {
          body: {
            host: "kuker",
            groups: [
              {
                class: "real",
                findings: [
                  finding("inc-1", "New listener 0.0.0.0:8080/tcp", true),
                  finding("inc-2", "New container whoami", false),
                ],
              },
            ],
            known: [],
            known_unreviewed: 0,
            waiting: 1,
          },
        };
      return { body: { as_of_seq: 1, items: [], next_cursor: null } };
    });
    renderAt("/incidents?host=kuker&scan=first", routes);
    expect(await screen.findByText("New listener 0.0.0.0:8080/tcp")).toBeInTheDocument();
    expect(screen.queryByText("New container whoami")).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "First-scan findings on kuker" })).toBeVisible();
    expect(screen.getByRole("link", { name: "Show every incident on kuker" })).toHaveAttribute(
      "href",
      "/incidents?tab=all&host=kuker",
    );
    const call = get.mock.calls.find(([p]) => p === "/api/v1/hosts/{name}/first-scan");
    expect(call?.[1]).toMatchObject({ params: { path: { name: "kuker" } } });
  });

  it("says when nothing from the first scan is left to decide", async () => {
    mockApi((path) => {
      if (path === "GET /api/v1/hosts") return { body: hosts };
      return {
        body: { host: "kuker", groups: [], known: [], known_unreviewed: 0, waiting: 0 },
      };
    });
    renderAt("/incidents?host=kuker&scan=first", routes);
    expect(await screen.findByText("Nothing left to review")).toBeInTheDocument();
  });
});
