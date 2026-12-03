import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../../api/client";
import { OperatorPage } from "./OperatorPage";
import {
  CONVERSATION,
  FakeEventSource,
  TURN,
  detail,
  NO_READS,
  fail,
  hostRoutes,
  message,
  ok,
  renderAt,
  routeCalls,
  summary,
} from "./testing";

vi.mock("../../api/client", async (original) => ({
  ...(await original<typeof import("../../api/client")>()),
  api: { GET: vi.fn(), POST: vi.fn(), PUT: vi.fn(), DELETE: vi.fn() },
}));

const GET = vi.mocked(api.GET) as unknown as ReturnType<typeof vi.fn>;
const POST = vi.mocked(api.POST) as unknown as ReturnType<typeof vi.fn>;
const DELETE = vi.mocked(api.DELETE) as unknown as ReturnType<typeof vi.fn>;
const PUT = vi.mocked(api.PUT) as unknown as ReturnType<typeof vi.fn>;

beforeEach(() => {
  FakeEventSource.instances = [];
  vi.stubGlobal("EventSource", FakeEventSource);
  sessionStorage.clear();
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe("OperatorPage", () => {
  it("shows loading while the conversations load", () => {
    routeCalls(GET, {});
    renderAt(<OperatorPage />, "/operator");
    expect(screen.getByText(/Loading conversations/)).toBeInTheDocument();
  });

  it("shows a load error with a retry instead of an empty list", async () => {
    routeCalls(GET, {
      "/api/v1/conversations": () => fail(500, "internal", "the store is unreachable"),
    });
    renderAt(<OperatorPage />, "/operator");
    expect(await screen.findByRole("alert")).toHaveTextContent(/the store is unreachable/i);
    expect(screen.getByRole("button", { name: "Try again" })).toBeInTheDocument();
    expect(screen.queryByText("No conversations yet")).not.toBeInTheDocument();
  });

  it("explains the Operator when there are no conversations", async () => {
    routeCalls(GET, { "/api/v1/conversations": () => ok({ items: [], as_of_seq: 1 }) });
    renderAt(<OperatorPage />, "/operator");
    expect(await screen.findByText("No conversations yet")).toBeInTheDocument();
    expect(screen.getByText(/It reads your hosts with read-only tools/)).toBeInTheDocument();
    // A question can be picked to start straight away.
    expect(screen.getByRole("button", { name: /How are my hosts doing\?/ })).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: /New chat/ }).length).toBeGreaterThan(0);
  });

  it("shows a conversation with its reads, the no-reads line, and never an approve control", async () => {
    const answers = [
      message({ id: "m1", ordinal: 1, role: "user", text: "Why did nginx restart?" }),
      message({
        tools: [
          { tool: "docker_ps", failed: false },
          { tool: "journal", failed: true },
        ],
      }),
      message({ id: "m3", ordinal: 3, role: "user", text: "And before?", turn: "t2" }),
      message({ id: "m4", ordinal: 4, text: `Nothing earlier.\n\n${NO_READS}`, turn: "t2" }),
    ];
    routeCalls(GET, {
      "/api/v1/conversations": () => ok({ items: [summary()], as_of_seq: 1 }),
      "/api/v1/conversations/{id}": () => ok(detail(answers)),
      ...hostRoutes(),
    });
    renderAt(<OperatorPage />, `/operator/${CONVERSATION}`);
    expect(await screen.findByRole("button", { name: /docker ps on nas/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /journal on nas/ })).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "failed" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /No host read/ })).toHaveAccessibleDescription(
      /No tool ran for this answer/,
    );
    expect(screen.getAllByRole("link", { name: /Why did nginx restart/ })[0]).toHaveAttribute(
      "aria-current",
      "page",
    );
    expect(screen.queryByRole("button", { name: /approve/i })).not.toBeInTheDocument();
  });

  it("streams the answer as it is written and refetches when it is committed", async () => {
    const pending = [
      message({ id: "m1", ordinal: 1, role: "user", text: "What runs on nas?" }),
      message({ status: "pending", text: "", completed_at: null }),
    ];
    let calls = 0;
    routeCalls(GET, {
      "/api/v1/conversations": () => ok({ items: [summary()], as_of_seq: 1 }),
      "/api/v1/conversations/{id}": () => {
        calls += 1;
        return ok(detail(pending, { turn_in_progress: { turn: TURN, message: "m2" } }));
      },
      ...hostRoutes(),
    });
    renderAt(<OperatorPage />, `/operator/${CONVERSATION}`);
    expect(
      await screen.findByRole("status", { name: "The Operator is working" }),
    ).toBeInTheDocument();
    const source = FakeEventSource.instances.at(-1);
    expect(source?.url).toContain(encodeURIComponent(`conversations:${CONVERSATION}`));
    act(() => {
      source?.emit("live.start", { conversation: CONVERSATION, turn: TURN, message: "m2" });
      source?.emit("live.tool", {
        conversation: CONVERSATION,
        turn: TURN,
        tool: "docker_ps",
        state: "started",
        failed: false,
      });
      source?.emit("live.text", {
        conversation: CONVERSATION,
        turn: TURN,
        attempt: 1,
        text: "Three containers run ",
      });
    });
    // What it is doing now, the read in progress, then the text flowing in.
    expect(screen.getByText("reading containers on nas…")).toBeInTheDocument();
    expect(await screen.findByText("Three containers run")).toBeInTheDocument();
    // Stop takes Send's place while it writes, so nothing around the box moves.
    expect(screen.getByRole("button", { name: "Stop answering" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Send/ })).not.toBeInTheDocument();
    const before = calls;
    act(() => source?.emit("journal", { seq: 11 }));
    await waitFor(() => expect(calls).toBeGreaterThan(before));
  });

  it("stops an answer that is being written", async () => {
    const pending = [message({ status: "pending", text: "", completed_at: null })];
    routeCalls(GET, {
      "/api/v1/conversations": () => ok({ items: [summary()], as_of_seq: 1 }),
      "/api/v1/conversations/{id}": () =>
        ok(detail(pending, { turn_in_progress: { turn: TURN, message: "m2" } })),
      ...hostRoutes(),
    });
    POST.mockImplementation(() => ok({ status: "cancelled" }));
    renderAt(<OperatorPage />, `/operator/${CONVERSATION}`);
    await userEvent.click(await screen.findByRole("button", { name: /Stop answering/ }));
    expect(POST).toHaveBeenCalledWith("/api/v1/conversations/{id}/turns/{turn}/cancel", {
      params: { path: { id: CONVERSATION, turn: TURN } },
    });
  });

  it("shows why an answer failed and retries it", async () => {
    const failed = [
      message({
        status: "failed",
        text: "",
        failure: "busy",
        failure_detail: "Try again in 12 minutes.",
      }),
    ];
    routeCalls(GET, {
      "/api/v1/conversations": () => ok({ items: [summary()], as_of_seq: 1 }),
      "/api/v1/conversations/{id}": () => ok(detail(failed)),
      ...hostRoutes(),
    });
    POST.mockImplementation(() => ok({}, 202));
    renderAt(<OperatorPage />, `/operator/${CONVERSATION}`);
    expect(
      await screen.findByText(/The model is busy.*Try again in 12 minutes\./),
    ).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Ask again" }));
    expect(POST).toHaveBeenCalledWith("/api/v1/conversations/{id}/messages/{message}/retry", {
      params: { path: { id: CONVERSATION, message: "m2" } },
    });
  });

  it("sends a question with Enter and keeps the draft when sending fails", async () => {
    routeCalls(GET, {
      "/api/v1/conversations": () =>
        ok({ items: [summary({ scope: { kind: "global" } })], as_of_seq: 1 }),
      "/api/v1/conversations/{id}": () => ok(detail([], { scope: { kind: "global" } })),
    });
    POST.mockImplementation(() => fail(503, "triage_off", "triage is not enabled"));
    renderAt(<OperatorPage />, `/operator/${CONVERSATION}`);
    expect(
      await screen.findByText(/An all-hosts chat has no tools, not even read-only ones/),
    ).toBeInTheDocument();
    expect(screen.getByText(/No tools in an all-hosts chat/)).toBeInTheDocument();
    const field = screen.getByLabelText("Your question");
    await userEvent.type(field, "Is anything down?{Enter}");
    const [path, options] = POST.mock.calls[0] as [
      string,
      { body: { text: string; turn: string } },
    ];
    expect(path).toBe("/api/v1/conversations/{id}/messages");
    expect(options.body.text).toBe("Is anything down?");
    expect(options.body.turn).toMatch(/^[0-9a-f-]{36}$/);
    expect(await screen.findByText(/the model is not set up on this hub/i)).toBeInTheDocument();
    expect(field).toHaveValue("Is anything down?");
    expect(sessionStorage.getItem(`domovoi.operator.draft.${CONVERSATION}`)).toBe(
      "Is anything down?",
    );
  });

  it("hides the all-hosts notice for good once closed, with a link to bring it back", async () => {
    localStorage.clear();
    routeCalls(GET, {
      "/api/v1/conversations": () =>
        ok({ items: [summary({ scope: { kind: "global" } })], as_of_seq: 1 }),
      "/api/v1/conversations/{id}": () => ok(detail([], { scope: { kind: "global" } })),
      ...hostRoutes(),
    });
    renderAt(<OperatorPage />, `/operator/${CONVERSATION}`);
    await userEvent.click(await screen.findByRole("button", { name: "Hide this note" }));
    expect(screen.queryByText(/No tools in an all-hosts chat/)).not.toBeInTheDocument();
    expect(localStorage.getItem("domovoi.operator.noToolsNoteHidden")).toBe("1");
    await userEvent.click(screen.getByRole("button", { name: "Move to a host" }));
    expect(screen.getByText(/No tools in an all-hosts chat/)).toBeInTheDocument();
    localStorage.clear();
  });

  it("moves an all-hosts chat to a connected host so it can read it", async () => {
    routeCalls(GET, {
      "/api/v1/conversations": () =>
        ok({ items: [summary({ scope: { kind: "global" } })], as_of_seq: 1 }),
      "/api/v1/conversations/{id}": () => ok(detail([], { scope: { kind: "global" } })),
      ...hostRoutes(),
    });
    PUT.mockImplementation(() => ok(summary({ scope: { kind: "host", host_name: "nas" } })));
    renderAt(<OperatorPage />, `/operator/${CONVERSATION}`);
    const move = await screen.findByRole("button", { name: "Move to nas" });
    expect(screen.getByRole("option", { name: "pi (offline)" })).toBeInTheDocument();
    await userEvent.click(move);
    const [path, options] = PUT.mock.calls[0] as [
      string,
      { params: { path: { id: string } }; body: { host: string } },
    ];
    expect(path).toBe("/api/v1/conversations/{id}/host");
    expect(options.params.path.id).toBe(CONVERSATION);
    expect(options.body.host).toBe("nas");
  });

  it("shows the question and the Operator starting at once, before the hub answers", async () => {
    routeCalls(GET, {
      "/api/v1/conversations": () =>
        ok({ items: [summary({ scope: { kind: "global" } })], as_of_seq: 1 }),
      "/api/v1/conversations/{id}": () => ok(detail([], { scope: { kind: "global" } })),
    });
    // The hub never answers in this test.
    POST.mockImplementation(() => new Promise(() => {}));
    renderAt(<OperatorPage />, `/operator/${CONVERSATION}`);
    await userEvent.type(await screen.findByLabelText("Your question"), "Is anything down?{Enter}");
    const messages = await screen.findByRole("list", { name: "Messages" });
    expect(within(messages).getByText("Is anything down?")).toBeInTheDocument();
    expect(screen.getByText("Sending…")).toBeInTheDocument();
    expect(screen.getByRole("status", { name: "The Operator is working" })).toBeInTheDocument();
  });

  it("asks for the scope before starting a chat", async () => {
    routeCalls(GET, {
      "/api/v1/conversations": () => ok({ items: [], as_of_seq: 1 }),
      ...hostRoutes(),
    });
    POST.mockImplementation(() => ok(detail([]), 201));
    renderAt(<OperatorPage />, "/operator");
    await userEvent.click(
      (await screen.findAllByRole("button", { name: /New chat/ }))[0] as HTMLElement,
    );
    await userEvent.click(await screen.findByRole("radio", { name: /nas/ }));
    await userEvent.click(screen.getByRole("button", { name: /Start chat/ }));
    expect(POST).toHaveBeenCalledWith("/api/v1/conversations", {
      body: { scope: { kind: "host", host: "nas" } },
    });
  });

  it("deletes a conversation only after a confirm step", async () => {
    routeCalls(GET, {
      "/api/v1/conversations": () => ok({ items: [summary()], as_of_seq: 1 }),
      "/api/v1/conversations/{id}": () => ok(detail([message()])),
      ...hostRoutes(),
    });
    DELETE.mockImplementation(() => ok(undefined, 204));
    renderAt(<OperatorPage />, `/operator/${CONVERSATION}`);
    await userEvent.click(await screen.findByRole("button", { name: "Delete this conversation…" }));
    expect(DELETE).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Delete for good" }));
    expect(DELETE).toHaveBeenCalledWith("/api/v1/conversations/{id}", {
      params: { path: { id: CONVERSATION } },
    });
    // Its row folds away in the list instead of vanishing.
    const row = screen
      .getAllByRole("link", { name: /Why did nginx restart/ })
      .at(-1)
      ?.closest("li");
    expect(row).toHaveAttribute("data-leaving");
  });
});
