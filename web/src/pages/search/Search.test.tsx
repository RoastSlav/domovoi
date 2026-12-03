import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { useState } from "react";
import { useLocation } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Schemas } from "../../api/client";
import { host } from "../hosts/testing";
import { mockApi, renderAt } from "../incidents/testing";
import { Palette } from "./Palette";
import { SearchPage } from "./SearchPage";

type HitDto = Schemas["SearchHitDto"];

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});
beforeEach(() => window.localStorage.clear());

function hit(over: Partial<HitDto>): HitDto {
  return {
    kind: "incident",
    id: "inc-1",
    title: "Qorvex almost full",
    detail: "warning",
    snippet: null,
    title_marks: [[0, 4]],
    snippet_marks: [],
    host: "nas",
    state: "open",
    at: new Date().toISOString(),
    version: null,
    fact: null,
    rule: null,
    score: 80,
    ...over,
  } as HitDto;
}

const groups = [
  {
    kind: "incident",
    total: 7,
    hits: [hit({}), hit({ id: "inc-2", title: "Qorvex slow", state: "resolved", score: 60 })],
  },
  {
    kind: "host",
    total: 1,
    hits: [hit({ kind: "host", id: "nas", title: "nas", state: "online", score: 50 })],
  },
];

function hub() {
  return mockApi((path, init) => {
    if (path === "GET /api/v1/hosts") return { body: [host("nas")] };
    if (path === "GET /api/v1/search") {
      const query = (init as { params: { query: { q: string; kinds?: string } } }).params.query;
      if (query.q.includes("zzqx")) return { body: { query: query.q, groups: [] } };
      const kinds = query.kinds?.split(",");
      return {
        body: { query: query.q, groups: groups.filter((g) => !kinds || kinds.includes(g.kind)) },
      };
    }
    return { status: 404, body: { error: "not_found", message: path } };
  });
}

function Where() {
  const { pathname, search } = useLocation();
  return <p data-testid="where">{pathname + search}</p>;
}

function PaletteHarness() {
  const [open, setOpen] = useState(true);
  return (
    <>
      <Palette open={open} onClose={() => setOpen(false)} />
      <Where />
    </>
  );
}

const routes = [
  { path: "/", element: <PaletteHarness /> },
  { path: "*", element: <Where /> },
];

describe("search palette", () => {
  it("offers places to go before anything is typed", () => {
    hub();
    renderAt("/", routes);
    const list = screen.getByRole("listbox", { name: "Results" });
    expect(within(list).getByRole("option", { name: /Add host/ })).toBeInTheDocument();
  });

  it("groups results by kind with counts, best group first, and the Operator last", async () => {
    hub();
    renderAt("/", routes);
    await userEvent.type(screen.getByRole("combobox"), "qorvex");
    const options = await screen.findAllByRole("option", { name: /Qorvex almost full/ });
    expect(options[0]).toHaveAttribute("aria-selected", "true");
    expect(screen.getByText("Incidents")).toBeInTheDocument();
    expect(screen.getByRole("option", { name: /Ask the Operator: qorvex/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /See all \d+ results/ })).toBeInTheDocument();
  });

  it("moves with the arrows and opens the chosen result with Enter", async () => {
    hub();
    renderAt("/", routes);
    const input = screen.getByRole("combobox");
    await userEvent.type(input, "qorvex");
    await screen.findAllByRole("option", { name: /Qorvex slow/ });
    await userEvent.keyboard("{ArrowDown}");
    expect(screen.getByRole("option", { name: /Qorvex slow/ })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    await userEvent.keyboard("{Enter}");
    await waitFor(() => expect(screen.getByTestId("where")).toHaveTextContent("/incidents/inc-2"));
  });

  it("finds settings itself, by the setting or by its section", async () => {
    hub();
    renderAt("/", routes);
    const input = screen.getByRole("combobox");
    await userEvent.type(input, "audit retention");
    expect(
      await screen.findByRole("option", { name: /How long data is kept/ }),
    ).toBeInTheDocument();
    await userEvent.clear(input);
    await userEvent.type(input, "backups kept");
    const found = await screen.findAllByRole("option", { name: /Backups kept/ });
    await userEvent.click(found.find((o) => !o.textContent?.includes("Ask"))!);
    await waitFor(() => expect(screen.getByTestId("where")).toHaveTextContent("field=backup.keep"));
  });

  it("shows every result on the search page with Ctrl+Enter", async () => {
    hub();
    renderAt("/", routes);
    await userEvent.type(screen.getByRole("combobox"), "qorvex");
    await screen.findAllByRole("option", { name: /Qorvex almost full/ });
    await userEvent.keyboard("{Control>}{Enter}{/Control}");
    await waitFor(() => expect(screen.getByTestId("where")).toHaveTextContent("/search?q=qorvex"));
  });
});

describe("search page", () => {
  const page = [{ path: "/search", element: <SearchPage /> }];

  it("shows each kind's best results with a link to the rest, and the kinds with counts", async () => {
    hub();
    const { container } = renderAt("/search?q=qorvex", page);
    const incidents = await screen.findByRole("region", { name: /Incidents/ });
    expect(within(incidents).getByRole("link", { name: /Qorvex almost full/ })).toHaveAttribute(
      "href",
      "/incidents/inc-1",
    );
    expect(
      within(incidents).getByRole("link", { name: /Show all 7 incidents/ }),
    ).toBeInTheDocument();
    const kinds = screen.getByRole("navigation", { name: "Kinds of result" });
    expect(within(kinds).getByRole("link", { name: /^All \d+$/ })).toHaveAttribute(
      "aria-current",
      "page",
    );
    expect(within(kinds).getByRole("link", { name: "Incidents 7" })).toBeInTheDocument();
    const results = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
    expect(results.violations).toEqual([]);
  });

  it("narrows to one kind from its tab", async () => {
    hub();
    renderAt("/search?q=qorvex", page);
    await userEvent.click(await screen.findByRole("link", { name: "Hosts 1" }));
    await waitFor(() => expect(screen.queryByRole("region", { name: /Incidents/ })).toBeNull());
    expect(screen.getByRole("region", { name: /Hosts/ })).toBeInTheDocument();
  });

  it("says when nothing matches and offers the question to the Operator", async () => {
    hub();
    renderAt("/search?q=zzqx", page);
    expect(await screen.findByText("Nothing matches “zzqx”")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Ask the Operator: zzqx/ })).toBeInTheDocument();
  });
});
