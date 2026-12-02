import { cleanup, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../../api/client";
import { reduceLive } from "./live";
import { OperatorPanel } from "./OperatorPanel";
import {
  CONVERSATION,
  FakeEventSource,
  TURN,
  detail,
  fail,
  host,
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

beforeEach(() => {
  FakeEventSource.instances = [];
  vi.stubGlobal("EventSource", FakeEventSource);
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe("OperatorPanel", () => {
  it("shows loading, then the most recent conversation with a link to the full page", async () => {
    routeCalls(GET, {
      "/api/v1/conversations": () => ok({ items: [summary()], as_of_seq: 1 }),
      "/api/v1/conversations/{id}": () => ok(detail([message()])),
    });
    renderAt(<OperatorPanel onClose={() => {}} />, "/");
    expect(screen.getByText(/Loading the conversation/)).toBeInTheDocument();
    expect(await screen.findByText(/out-of-memory kill/)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Open the full page" })).toHaveAttribute(
      "href",
      `/operator/${CONVERSATION}`,
    );
    expect(screen.getByRole("complementary", { name: "Operator" })).toBeInTheDocument();
  });

  it("moves focus in and closes on Escape", async () => {
    routeCalls(GET, { "/api/v1/conversations": () => ok({ items: [summary()], as_of_seq: 1 }) });
    const onClose = vi.fn();
    renderAt(<OperatorPanel onClose={onClose} />, "/");
    expect(screen.getByRole("heading", { name: "Operator" })).toHaveFocus();
    await userEvent.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalled();
  });

  it("starts a new chat when there is none yet", async () => {
    routeCalls(GET, {
      "/api/v1/conversations": () => ok({ items: [], as_of_seq: 1 }),
      "/api/v1/hosts": () => ok([host("nas")]),
    });
    renderAt(<OperatorPanel onClose={() => {}} />, "/");
    expect(
      await screen.findByRole("group", { name: "What is this chat about?" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: /All hosts/ })).toBeChecked();
  });

  it("shows a load error with a retry", async () => {
    routeCalls(GET, {
      "/api/v1/conversations": () => fail(503, "unavailable", "the hub is starting"),
    });
    renderAt(<OperatorPanel onClose={() => {}} />, "/");
    expect(await screen.findByRole("alert")).toHaveTextContent(/the hub is starting/i);
  });
});

describe("live answer", () => {
  it("starts over on a new attempt and ignores a discarded answer", () => {
    let state = reduceLive(null, { event: "live.start", data: { turn: TURN, message: "m2" } });
    state = reduceLive(state, {
      event: "live.text",
      data: { turn: TURN, attempt: 1, text: "first" },
    });
    state = reduceLive(state, { event: "live.text", data: { turn: TURN, attempt: 2, text: "" } });
    expect(state?.text).toBe("");
    state = reduceLive(state, {
      event: "live.tool",
      data: { turn: TURN, tool: "journal", state: "started", failed: false },
    });
    state = reduceLive(state, {
      event: "live.tool",
      data: { turn: TURN, tool: "journal", state: "finished", failed: true },
    });
    expect(state?.tools).toEqual([{ tool: "journal", finished: true, failed: true }]);
    expect(
      reduceLive(state, { event: "live.end", data: { turn: TURN, status: "discarded" } }),
    ).toBeNull();
  });
});
