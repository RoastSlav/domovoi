import { cleanup, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../../api/client";
import { OperatorPage } from "./OperatorPage";
import { cleanRefs, refsIn, shortId, withoutRefs } from "./refData";
import { withoutCarded } from "./Refs";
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

  it("drops a carded tag with the dash that led into it", () => {
    expect(withoutCarded("The port on domovoi — [incident:a1].")).toBe("The port on domovoi.");
  });

  it("mends an id written with look-alike hyphens, as gpt-oss writes them", () => {
    const written = "on laptop2 [incident:01a23aef-327b‑7759‑af18]";
    expect(cleanRefs(written)).toBe("on laptop2 [incident:01a23aef-327b-7759-af18]");
    expect(refsIn(cleanRefs(written))).toEqual([
      { kind: "incident", id: "01a23aef-327b-7759-af18" },
    ]);
    expect(withoutRefs(written)).toBe("on laptop2");
  });

  it("says on an incident card that its operation waits for approval, with one Open button", async () => {
    const WAITING = "0190a0a0-0000-7000-8000-0000000000bb";
    routeCalls(GET, {
      "/api/v1/conversations": () => ok({ items: [summary()], as_of_seq: 1 }),
      "/api/v1/conversations/{id}": () =>
        ok(detail([message({ text: "Not yet: it waits [incident:inc1]." })])),
      "/api/v1/incidents/{id}": () =>
        ok({
          host: "laptop2",
          incident: {
            id: "inc1",
            title: "Running on battery",
            status: "open",
            check: "power.supply",
          },
          operations: [{ id: WAITING, status: "waiting_approval", kind: "investigate", goal: "g" }],
        }),
      ...hostRoutes(),
    });
    renderAt(<OperatorPage />, `/operator/${CONVERSATION}`);
    const cards = await screen.findByRole("list", { name: "Mentioned in this answer" });
    expect(
      await within(cards).findByText("Its operation waits for your approval"),
    ).toBeInTheDocument();
    expect(within(cards).getAllByRole("link")).toHaveLength(1);
    expect(within(cards).getByRole("link", { name: /Open incident/ })).toHaveAttribute(
      "href",
      "/incidents/inc1",
    );
    expect(WAITING).toBeTruthy();
  });

  it("tells an incident and its operation apart by the end of their ids", () => {
    // Made at the same moment, they share the start of their ids.
    expect(shortId("01a23aef-327b-7759-af18-1f3efb452ee5")).toBe("#452ee5");
    expect(shortId("01a23aef-327d-7245-b0c9-bf31d619d10f")).toBe("#19d10f");
  });

  it("drops a bare id the model wrote out next to its card", () => {
    const live =
      "Its operation is waiting (operation 01a23aef‑327d‑7245‑b0c9‑bf31d619d10f) [operation:o1].";
    expect(withoutCarded(live)).toBe("Its operation is waiting.");
  });

  it("keeps two bold phrases side by side as they are", () => {
    expect(withoutCarded("**nginx** **restarted** [incident:a1].")).toBe(
      "**nginx** **restarted**.",
    );
  });

  it("leaves no empty bold or trailing dash where a tag stood in for the name", () => {
    // The model puts a narrow no-break space between a dash and the tag.
    const live =
      "Yes. The incident **[incident:a1]** on *domovoi* has an associated operation:\n\n" +
      "* **investigate succeeded** – [operation:o1]  \n\nNo additional operations.";
    expect(withoutCarded(live)).toBe(
      "Yes. The incident on *domovoi* has an associated operation:\n\n" +
        "* **investigate succeeded**\n\nNo additional operations.",
    );
  });

  it("shows the first ones as cards only, a later one as a chip, and no removed one", async () => {
    const text = `The restart [operation:${OPERATION}] on nas [host:id-nas] closed [incident:gone1]; pi [host:id-pi] is fine.`;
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

    // Named once in the prose: the carded tags leave no trace, not even their space.
    expect(await screen.findByText(/The restart on nas closed;/)).toBeInTheDocument();
    const cards = screen.getByRole("list", { name: "Mentioned in this answer" });
    const open = await within(cards).findByRole("link", { name: "Open host nas" });
    expect(open).toHaveAttribute("href", "/hosts/nas");
    expect(
      await within(cards).findByRole("link", { name: /Open operation Restart nginx/ }),
    ).toHaveAttribute("href", `/operations/${OPERATION}`);
    // The removed incident gets no card: only the operation and the host.
    expect(within(cards).getAllByRole("listitem")).toHaveLength(2);
    // The fourth is past the cards, so it stays in the text as a chip.
    expect(await screen.findByRole("link", { name: "pi" })).toHaveAttribute("href", "/hosts/pi");
  });
});
