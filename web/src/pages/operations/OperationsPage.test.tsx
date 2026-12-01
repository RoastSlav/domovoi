import { cleanup, screen, within } from "@testing-library/react";
import axe from "axe-core";
import { afterEach, describe, expect, it, vi } from "vitest";
import { OperationsPage } from "./OperationsPage";
import { hosts, mockApi, renderAt, summary } from "./testing";

const routes = [{ path: "/operations", element: <OperationsPage /> }];

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

type Init = { params?: { query?: { status?: string } } };

/** A hub whose operations are the given summaries, filtered by status like the real one. */
function hub(items: ReturnType<typeof summary>[]) {
  return (path: string, init?: unknown) => {
    if (path === "GET /api/v1/hosts") return { body: hosts };
    if (path === "GET /api/v1/operations") {
      const status = (init as Init | undefined)?.params?.query?.status;
      return {
        body: { items: items.filter((o) => !status || o.status === status), as_of_seq: 1 },
      };
    }
    return { status: 404, body: { error: "not_found", message: "no" } };
  };
}

describe("OperationsPage", () => {
  it("opens on what waits for the owner, marked as needing them", async () => {
    mockApi(hub([summary("waiting"), summary("success")]));
    const { container } = renderAt("/operations", routes);
    const row = (await screen.findByRole("link", { name: /find out why plex/ })).closest("tr")!;
    expect(within(row).getByText("Waiting for your approval")).toBeInTheDocument();
    expect(screen.queryByText(/succeeded/i)).not.toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Waiting on you" })).toHaveAttribute(
      "aria-current",
      "page",
    );
    expect(within(row).getByText("nas")).toBeInTheDocument();
    const results = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
    expect(results.violations).toEqual([]);
  });

  it("says why an operation paused", async () => {
    mockApi(hub([summary("budget")]));
    renderAt("/operations", routes);
    expect(await screen.findByText("Its actions budget is spent")).toBeInTheDocument();
  });

  it("opens on running work when nothing waits for the owner", async () => {
    mockApi(hub([summary("retry")]));
    renderAt("/operations", routes);
    expect(await screen.findByRole("link", { name: /find out why plex/ })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Running" })).toHaveAttribute("aria-current", "page");
  });

  it("says plainly when there is nothing in a group", async () => {
    mockApi(hub([]));
    renderAt("/operations?tab=finished", routes);
    expect(await screen.findByText("Nothing here")).toBeInTheDocument();
  });

  it("shows a failed load as an error with a retry, not as an empty list", async () => {
    mockApi((path) =>
      path === "GET /api/v1/hosts"
        ? { body: hosts }
        : { status: 500, body: { error: "internal", message: "the store is unreachable" } },
    );
    renderAt("/operations?tab=all", routes);
    expect(await screen.findByRole("alert")).toHaveTextContent(/store is unreachable/i);
    expect(screen.queryByText("Nothing here")).not.toBeInTheDocument();
  });
});
