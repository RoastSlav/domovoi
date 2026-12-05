import { cleanup, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Schemas } from "../../api/client";
import { IncidentPage } from "./IncidentPage";
import { detail, incident, mockApi, renderAt } from "./testing";

const routes = [{ path: "/incidents/:id", element: <IncidentPage /> }];
const gpu = { id: "inc-gpu", title: "nvidia-cdi-refresh.service failed" };

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function hub(links: Schemas["IncidentLinksDto"]) {
  const body = detail(incident({ title: "Plex is down" }), { links });
  return (path: string) => {
    if (path === "GET /api/v1/incidents/{id}") return { body };
    if (path === "GET /api/v1/incidents/{id}/similar-operations")
      return { body: { as_of_seq: 1, label: "", items: [] } };
    if (path === "GET /api/v1/incidents/{id}/followups") return { body: { turns: [] } };
    return { status: 204 };
  };
}

describe("LinksSection", () => {
  it("confirms the cause triage proposed", async () => {
    const calls = mockApi(
      hub({
        affected: [],
        by_relation: false,
        proposed: {
          incident: gpu,
          why: "Plex fails in cuInit since the driver unit failed.",
          relation: "unit plexmediaserver.service depends on unit nvidia-cdi-refresh.service",
        },
      }),
    );
    renderAt("/incidents/inc-1", routes);
    expect(await screen.findByRole("link", { name: gpu.title })).toHaveAttribute(
      "href",
      "/incidents/inc-gpu",
    );
    expect(screen.getByText(/Confirming also remembers/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Confirm cause" }));
    expect(calls.post).toHaveBeenCalledWith(
      "/api/v1/incidents/{id}/link/confirm",
      expect.anything(),
    );
    expect(await screen.findByText("It now follows its cause.")).toBeInTheDocument();
  });

  it("asks whether to remove the relation when undoing a link it made", async () => {
    const calls = mockApi(hub({ affected: [], by_relation: true, follows: gpu }));
    renderAt("/incidents/inc-1", routes);
    await userEvent.click(await screen.findByRole("button", { name: "Not related" }));
    expect(calls.post).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Unlink only" }));
    expect(calls.post).toHaveBeenCalledWith("/api/v1/incidents/{id}/unlink", {
      params: { path: { id: "inc-1" } },
      body: { remove_relation: false },
    });
  });

  it("undoes a link the owner made by hand at once", async () => {
    const calls = mockApi(hub({ affected: [], by_relation: false, follows: gpu }));
    renderAt("/incidents/inc-1", routes);
    await userEvent.click(await screen.findByRole("button", { name: "Not related" }));
    expect(calls.post).toHaveBeenCalledWith("/api/v1/incidents/{id}/unlink", {
      params: { path: { id: "inc-1" } },
      body: { remove_relation: false },
    });
  });

  it("lists what follows the cause, and is absent when nothing is linked", async () => {
    mockApi(hub({ affected: [{ id: "inc-plex", title: "Plex is down" }], by_relation: false }));
    renderAt("/incidents/inc-1", routes);
    expect(await screen.findByRole("link", { name: "Plex is down" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Not related" })).not.toBeInTheDocument();
    cleanup();
    mockApi(hub({ affected: [], by_relation: false }));
    renderAt("/incidents/inc-1", routes);
    await screen.findByRole("heading", { level: 1, name: "Plex is down" });
    expect(screen.queryByRole("heading", { name: "Linked incidents" })).not.toBeInTheDocument();
  });
});
