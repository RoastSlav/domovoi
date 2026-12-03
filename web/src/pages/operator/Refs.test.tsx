import { cleanup, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../../api/client";
import { OperatorPage } from "./OperatorPage";
import { refsIn, withoutRefs } from "./refData";
import {
  CONVERSATION,
  FakeEventSource,
  detail,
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
const OPERATION = "0190a0a0-0000-7000-8000-0000000000aa";

beforeEach(() => {
  FakeEventSource.instances = [];
  vi.stubGlobal("EventSource", FakeEventSource);
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe("references in an answer", () => {
  it("finds each reference once, in order", () => {
    expect(refsIn("a [host:h1] b [operation:o-2] c [host:h1] [note:x]")).toEqual([
      { kind: "host", id: "h1" },
      { kind: "operation", id: "o-2" },
    ]);
  });

  it("hides references while the answer is still written, half-written ones too", () => {
    expect(withoutRefs("Check nas [host:h1] and [incident:ab")).toBe("Check nas and");
  });

  it("draws them as named chips and cards that open the thing, and marks a removed one", async () => {
    const text = `The restart [operation:${OPERATION}] on nas [host:id-nas] closed [incident:gone1].`;
    routeCalls(GET, {
      "/api/v1/conversations": () => ok({ items: [summary()], as_of_seq: 1 }),
      "/api/v1/conversations/{id}": () => ok(detail([message({ text })])),
      "/api/v1/operations/{id}": () =>
        ok({
          operation: {
            id: OPERATION,
            goal: "Restart nginx after the out-of-memory kill",
            status: "succeeded",
            kind: "remediate",
          },
        }),
      "/api/v1/incidents/{id}": () => fail(404, "not_found", "no such incident"),
      ...hostRoutes(),
    });
    renderAt(<OperatorPage />, `/operator/${CONVERSATION}`);

    const chip = await screen.findByRole("link", {
      name: "Restart nginx after the out-of-memory kill",
    });
    expect(chip).toHaveAttribute("href", `/operations/${OPERATION}`);
    expect(await screen.findByText("removed incident")).toBeInTheDocument();

    const cards = screen.getByRole("list", { name: "Mentioned in this answer" });
    const open = await within(cards).findByRole("link", { name: "Open host nas" });
    expect(open).toHaveAttribute("href", "/hosts/nas");
    expect(within(cards).getByRole("link", { name: /Open operation Restart nginx/ })).toBeVisible();
    // The removed incident gets no card: only the operation and the host.
    expect(within(cards).getAllByRole("listitem")).toHaveLength(2);
  });
});
