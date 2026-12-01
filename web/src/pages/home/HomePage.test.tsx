import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../../api/client";
import {
  approvalDetail,
  host,
  incident,
  minutes,
  operation,
  page,
  renderPage,
  serve,
  type FakeHub,
} from "../attention/testing";
import { HomePage } from "./HomePage";

vi.mock("../../api/client", async (original) => ({
  ...(await original<typeof import("../../api/client")>()),
  api: { GET: vi.fn(), POST: vi.fn(), DELETE: vi.fn() },
}));

const approval = operation("op-approve", "waiting_approval", { goal: "Restart container plex" });
const running = operation("op-run", "running", {
  goal: "Investigate disk usage on tyron",
  hosts: ["id-tyron"],
});

const hub: FakeHub = {
  "/api/v1/hosts": [host("nas"), host("tyron", { open_incidents: 1 }), host("kuker")],
  "/api/v1/operations": ({ status }) =>
    page(status === "waiting_approval" ? [approval] : status === "running" ? [running] : []),
  "/api/v1/operations/{id}": approvalDetail(approval, 42),
  "/api/v1/incidents": ({ group, status }) =>
    group === "needs_action"
      ? page([incident("inc-crit", "critical", { title: "Disk /srv is 92% full" })])
      : status === "resolved"
        ? page([
            incident("inc-old", "warning", {
              title: "container.restart_loop",
              status: "resolved",
              opened_at: minutes(-3000),
              resolved_at: minutes(-120),
              host_id: "id-kuker",
            }),
          ])
        : page([]),
  "/api/v1/audit": page([
    {
      seq: 7,
      at: minutes(-60),
      actor: "user:1",
      kind: "execution.approved",
      subject: "execution:x",
      detail: '{"operation":"o","host":"nas","contract":"restart jellyfin"}',
      detail_truncated: false,
    },
  ]),
  "/api/v1/expected-signals": [
    {
      id: "s1",
      host: "nas",
      check: "ssh.login",
      target: "10.0.0.5",
      observed_at: minutes(-200),
      rule_id: "r",
      summary: "login",
    },
  ],
  "/api/v1/digest/preview": {
    date: "2026-11-29",
    hosts: [],
    markdown: "",
    next_send_at: "2026-11-30T08:00:00+00:00",
  },
  "/api/v1/hosts/{name}/helper": {
    host: "nas",
    key_state: "pinned",
    attestation: { state: "verified" },
    helper: { state: "ok", ops: [] },
  },
};

/** One quiet host with a trusted helper. */
const quiet: FakeHub = {
  "/api/v1/hosts": [host("nas")],
  "/api/v1/hosts/{name}/helper": hub["/api/v1/hosts/{name}/helper"] ?? null,
};

beforeEach(() => window.localStorage.clear());
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("HomePage", () => {
  it("says it is loading while the hub has not answered", () => {
    serve(api, { "/api/v1/hosts": "never" });
    renderPage(<HomePage />);
    expect(screen.getByRole("status")).toHaveTextContent("Looking around the house");
  });

  it("shows a load error with a retry instead of a quiet house", async () => {
    serve(api, { "/api/v1/operations": { status: 500 } });
    renderPage(<HomePage />);
    expect(await screen.findByRole("alert")).toHaveTextContent("The hub broke");
    expect(screen.queryByText("Nothing needs you.")).not.toBeInTheDocument();
  });

  it("asks for the first host when there are none", async () => {
    serve(api, { "/api/v1/hosts": [] });
    renderPage(<HomePage />);
    expect(await screen.findByRole("heading", { name: "Add your first host" })).toBeVisible();
    expect(screen.getByRole("link", { name: /Go to Hosts/ })).toHaveAttribute("href", "/hosts");
  });

  it("says nothing needs you on a quiet house and hides the empty sections", async () => {
    serve(api, quiet);
    renderPage(<HomePage />);
    expect(await screen.findByRole("heading", { name: "Nothing needs you." })).toBeVisible();
    expect(screen.getByText("The house is quiet.")).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: /Needs you/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: /Work in progress/ })).not.toBeInTheDocument();
  });

  it("shows what needs you, the work, the hosts and the night's events", async () => {
    serve(api, hub);
    const { container } = renderPage(<HomePage />);
    expect(await screen.findByRole("heading", { name: "Two things need you." })).toBeVisible();
    expect(screen.getByText("1 operation running.")).toBeInTheDocument();

    const needs = screen.getByRole("list", { name: "Needs you" });
    expect(within(needs).getAllByRole("listitem")).toHaveLength(2);
    expect(await within(needs).findByText("42 min")).toBeInTheDocument();

    const work = screen.getByRole("list", { name: "Work in progress" });
    expect(within(work).getByText("Investigate disk usage on tyron")).toBeInTheDocument();

    const table = screen.getByRole("table");
    expect(within(table).getByRole("rowheader", { name: /tyron/ })).toBeInTheDocument();
    expect(within(table).getByText("1 critical incident")).toBeInTheDocument();
    expect(within(table).getByText("1 approval waiting")).toBeInTheDocument();
    expect((await within(table).findAllByText("Trusted")).length).toBeGreaterThan(0);

    const round = screen.getByRole("complementary", { name: "Since your last visit" });
    expect(await within(round).findByText("Approved by you")).toBeInTheDocument();
    expect(within(round).getByText("Resolved")).toBeInTheDocument();
    expect(within(round).getByText("1 event explained")).toBeInTheDocument();
    expect(within(round).getByText("Now")).toBeInTheDocument();
    expect(within(round).getByRole("link", { name: /Full history/ })).toHaveAttribute(
      "href",
      "/audit",
    );

    expect(await screen.findByText(/Next digest/)).toBeInTheDocument();
    expect(screen.getByText(/3 of 3 agents reporting/)).toBeInTheDocument();

    const results = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
    expect(results.violations).toEqual([]);

    await userEvent.click(within(needs).getByRole("button", { name: /Review plan/ }));
    expect(screen.getByTestId("where")).toHaveTextContent("/operations/op-approve");
  });

  it("asks the Operator in a new all-hosts conversation and opens it", async () => {
    serve(api, {
      ...quiet,
      "POST /api/v1/conversations": { id: "conv-1" },
      "POST /api/v1/conversations/{id}/messages": { user: {}, assistant: {}, as_of_seq: 1 },
    });
    renderPage(<HomePage />);
    const ask = await screen.findByRole("button", { name: "Ask" });
    expect(ask).toBeDisabled();

    await userEvent.type(
      screen.getByRole("textbox", { name: "Ask the Operator" }),
      "Why is nas slow?",
    );
    await userEvent.click(ask);

    expect(await screen.findByTestId("where")).toHaveTextContent("/operator/conv-1");
    expect(api.POST).toHaveBeenCalledWith("/api/v1/conversations", {
      body: { scope: { kind: "global" } },
    });
    expect(api.POST).toHaveBeenCalledWith(
      "/api/v1/conversations/{id}/messages",
      expect.objectContaining({
        params: { path: { id: "conv-1" } },
        body: expect.objectContaining({ text: "Why is nas slow?" }),
      }),
    );
  });

  it("shows why the question could not be asked", async () => {
    serve(api, {
      ...quiet,
      "POST /api/v1/conversations": { status: 503 },
    });
    renderPage(<HomePage />);
    await userEvent.type(await screen.findByRole("textbox", { name: "Ask the Operator" }), "Hi");
    await userEvent.click(screen.getByRole("button", { name: "Ask" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("The hub broke");
  });

  it("removes the new conversation when the question could not be sent", async () => {
    serve(api, {
      ...quiet,
      "POST /api/v1/conversations": { id: "conv-1" },
      "POST /api/v1/conversations/{id}/messages": { status: 503 },
    });
    vi.mocked(api.DELETE).mockResolvedValue({ data: undefined, response: new Response() } as never);
    renderPage(<HomePage />);
    await userEvent.type(await screen.findByRole("textbox", { name: "Ask the Operator" }), "Hi");
    await userEvent.click(screen.getByRole("button", { name: "Ask" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("The hub broke");
    expect(api.DELETE).toHaveBeenCalledWith("/api/v1/conversations/{id}", {
      params: { path: { id: "conv-1" } },
    });
  });
});
