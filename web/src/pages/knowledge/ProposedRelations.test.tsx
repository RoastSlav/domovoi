import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { KnowledgePage } from "./KnowledgePage";
import { fact, host, mockApi, relation, renderAt } from "./testing";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const routes = [{ path: "/knowledge", element: <KnowledgePage /> }];

function hub(links: ReturnType<typeof relation>[]) {
  return mockApi((path) => {
    if (path === "GET /api/v1/hosts") return { body: [host("nas"), host("pi")] };
    if (path === "GET /api/v1/knowledge/facts") return { body: { items: [fact()] } };
    if (path === "GET /api/v1/knowledge/relations") return { body: { items: links } };
    if (path === "GET /api/v1/knowledge/entities") return { body: [] };
    if (path === "GET /api/v1/notes") return { body: [] };
    return { body: relation() };
  });
}

describe("ProposedRelations", () => {
  it("asks about a relation triage proposed, and makes it the owner's", async () => {
    const calls = hub([relation({ id: "rel-9", source: "inferred" })]);
    renderAt("/knowledge", routes);
    const section = await screen.findByRole("region", { name: /How your setup fits together/ });
    await userEvent.click(within(section).getByRole("button", { name: "It does" }));
    expect(calls.post).toHaveBeenCalledWith("/api/v1/knowledge/relations/{id}/accept", {
      params: { path: { id: "rel-9" } },
    });
  });

  it("turns a proposed relation down", async () => {
    const calls = hub([relation({ id: "rel-9", source: "inferred", version: 3 })]);
    renderAt("/knowledge", routes);
    const section = await screen.findByRole("region", { name: /How your setup fits together/ });
    await userEvent.click(within(section).getByRole("button", { name: "It does not" }));
    expect(calls.post).toHaveBeenCalledWith("/api/v1/knowledge/relations/{id}/retract", {
      params: { path: { id: "rel-9" } },
      body: { expected_version: 3 },
    });
  });

  it("asks nothing about the owner's own relations", async () => {
    hub([relation()]);
    renderAt("/knowledge", routes);
    await screen.findByRole("region", { name: /What Domovoi knows/ });
    expect(
      screen.queryByRole("region", { name: /How your setup fits together/ }),
    ).not.toBeInTheDocument();
  });
});
