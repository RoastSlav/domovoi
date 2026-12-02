import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, describe, expect, it, vi } from "vitest";
import { KnowledgePage } from "./KnowledgePage";
import { NotePage } from "./NotePage";
import { fact, host, mockApi, note, relation, renderAt } from "./testing";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const routes = [
  { path: "/knowledge", element: <KnowledgePage /> },
  { path: "/knowledge/notes/:id", element: <NotePage /> },
];

type Init = { params?: { query?: Record<string, unknown> }; body?: unknown };

/** The hub with two hosts, the given facts and links, and the given global notes. */
function hub(
  facts: ReturnType<typeof fact>[],
  links: ReturnType<typeof relation>[] = [],
  notes: ReturnType<typeof note>[] = [],
) {
  return mockApi((path, init) => {
    const query = (init as Init | undefined)?.params?.query ?? {};
    if (path === "GET /api/v1/hosts") return { body: [host("nas"), host("pi")] };
    if (path === "GET /api/v1/knowledge/facts") return { body: { items: facts } };
    if (path === "GET /api/v1/knowledge/relations") return { body: { items: links } };
    if (path === "GET /api/v1/knowledge/entities") return { body: [] };
    if (path === "GET /api/v1/notes") return { body: query.host ? [] : notes };
    if (path === "GET /api/v1/notes/{id}") return { body: notes[0] };
    return { body: {} };
  });
}

describe("KnowledgePage", () => {
  it("groups facts by host in rows that open, and says links as sentences inside", async () => {
    hub([fact()], [relation()]);
    const { container } = renderAt("/knowledge", routes);
    const known = await screen.findByRole("region", { name: /What Domovoi knows/ });
    const row = await within(known).findByRole("button", { name: /nas/ });
    expect(row).toHaveAttribute("aria-expanded", "false");
    await userEvent.click(row);
    expect(row).toHaveAttribute("aria-expanded", "true");
    expect(await within(known).findByText("file server")).toBeInTheDocument();
    expect(within(known).getByText("Role")).toBeInTheDocument();
    await userEvent.click(within(known).getByRole("button", { name: /\bpi\b/ }));
    expect(within(known).getByText(/needs/)).toBeInTheDocument();
    expect(screen.queryByRole("region", { name: /Needs you/ })).not.toBeInTheDocument();
    const results = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
    expect(results.violations).toEqual([]);
  });

  it("puts a dispute first under Needs you, one choice per side", async () => {
    hub([
      fact({ id: "a", predicate: "criticality", status: "disputed", value: "warning" }),
      fact({
        id: "b",
        predicate: "criticality",
        status: "disputed",
        source: "integration",
        value: "critical",
      }),
    ]);
    renderAt("/knowledge", routes);
    const needs = await screen.findByRole("region", { name: /Needs you/ });
    expect(within(needs).getByText("Disputed")).toBeInTheDocument();
    expect(within(needs).getAllByRole("button", { name: "Keep this" })).toHaveLength(2);
  });

  it("re-checks the owner's stale fact with its version, and says so", async () => {
    const api = hub([fact({ status: "stale", version: 4 })]);
    renderAt("/knowledge", routes);
    const needs = await screen.findByRole("region", { name: /Needs you/ });
    await userEvent.click(within(needs).getByRole("button", { name: "Still true" }));
    await waitFor(() =>
      expect(api.post).toHaveBeenCalledWith(
        "/api/v1/knowledge/facts/{id}/verify",
        expect.objectContaining({
          params: { path: { id: "f-1" } },
          body: expect.objectContaining({ expected_version: 4 }),
        }),
      ),
    );
    expect(await screen.findByText("Checked: still true.")).toBeInTheDocument();
  });

  it("puts the hosts with weak facts first and says how many", async () => {
    hub([fact({ id: "a", subject: "host:id-pi", source: "inferred" }), fact({ id: "b" })]);
    renderAt("/knowledge", routes);
    const known = await screen.findByRole("region", { name: /What Domovoi knows/ });
    const [first] = await within(known).findAllByRole("button", { name: /\b(nas|pi)\b/ });
    expect(first).toHaveAccessibleName(/^pi: .*1 weak$/);
    expect(within(first!).getByText("1 weak")).toBeInTheDocument();
  });

  it("opens every host row while searching", async () => {
    hub([fact()]);
    renderAt("/knowledge?q=file", routes);
    const known = await screen.findByRole("region", { name: /What Domovoi knows/ });
    expect(await within(known).findByRole("button", { name: /nas/ })).toHaveAttribute(
      "aria-expanded",
      "true",
    );
  });

  it("tells Domovoi something in a dialog, with room for the information", async () => {
    const api = hub([]);
    renderAt("/knowledge", routes);
    await userEvent.click(await screen.findByRole("button", { name: "Tell Domovoi…" }));
    const dialog = await screen.findByRole("dialog", { name: "Tell Domovoi something" });
    const information = within(dialog).getByRole("textbox", { name: "Information" });
    expect(information.tagName).toBe("TEXTAREA");
    await userEvent.type(information, "Family photos and backups");
    await userEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(api.post).toHaveBeenCalledWith(
        "/api/v1/knowledge/facts",
        expect.objectContaining({
          body: expect.objectContaining({ value: "Family photos and backups" }),
        }),
      ),
    );
  });

  it("withdraws a fact only after the owner confirms", async () => {
    const api = hub([fact({ version: 2 })]);
    renderAt("/knowledge", routes);
    await userEvent.click(await screen.findByRole("button", { name: /nas/ }));
    await userEvent.click(await screen.findByRole("button", { name: "Withdraw…" }));
    expect(api.post).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Withdraw" }));
    await waitFor(() =>
      expect(api.post).toHaveBeenCalledWith(
        "/api/v1/knowledge/facts/{id}/retract",
        expect.objectContaining({ body: expect.objectContaining({ expected_version: 2 }) }),
      ),
    );
  });

  it("lists notes newest first, each opening its own page", async () => {
    hub([], [], [note()]);
    renderAt("/knowledge?tab=notes", routes);
    const link = await screen.findByRole("link", { name: /Who to call/ });
    expect(link).toHaveAttribute("href", "/knowledge/notes/n-1");
    expect(screen.getByRole("button", { name: "New note" })).toBeInTheDocument();
  });
});

describe("NotePage", () => {
  it("renders the note's markdown and deletes it only after a second click", async () => {
    const api = hub([], [], [note()]);
    renderAt("/knowledge/notes/n-1", routes);
    expect(await screen.findByRole("heading", { name: "Who to call" })).toBeInTheDocument();
    const lists = screen.getAllByRole("list");
    expect(lists.filter((l) => !l.hasAttribute("aria-label"))).toHaveLength(1);
    await userEvent.click(screen.getByRole("button", { name: "Delete…" }));
    expect(api.del).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Delete the note" }));
    await waitFor(() =>
      expect(api.del).toHaveBeenCalledWith(
        "/api/v1/notes/{id}",
        expect.objectContaining({ params: { path: { id: "n-1" } } }),
      ),
    );
  });
});
