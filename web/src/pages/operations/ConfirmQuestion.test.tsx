import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Schemas } from "../../api/client";
import { OperationPage } from "./OperationPage";
import { detail, hosts, mockApi, renderAt, traces } from "./testing";

const routes = [{ path: "/operations/:id", element: <OperationPage /> }];
const at = `/operations/${traces.waiting.operation.id}`;

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const QUESTION = "Did you open port 3000 on this host?";

function asking(confirm: boolean): Schemas["OperationDetailDto"] {
  return detail("waiting", {
    executions: [],
    operation: {
      status: "waiting_user",
      waiting_for: ["user"],
      question: {
        step: "01900000-0000-7000-8000-000000010099",
        text: QUESTION,
        expires_at: new Date(Date.now() + 3600_000).toISOString(),
        confirm,
      },
    },
  });
}

/** The operation as the hub shows it once a pick answered the question. */
function answered(choice: "yes" | "no", text: string): Schemas["OperationDetailDto"] {
  const body = asking(true);
  return {
    ...body,
    operation: {
      ...body.operation,
      status: "running",
      waiting_for: [],
      question: null,
      answer: { question: QUESTION, text, choice, at: new Date().toISOString() },
    },
  };
}

function hub(
  state: { body: Schemas["OperationDetailDto"] },
  after: Schemas["OperationDetailDto"],
  effect: string,
) {
  return (path: string) => {
    if (path === "GET /api/v1/hosts") return { body: hosts };
    if (path === "GET /api/v1/operations/{id}") return { body: state.body };
    if (path === "GET /api/v1/operations/{id}/similar")
      return { body: { as_of_seq: 1, label: "", items: [] } };
    if (path === "POST /api/v1/operations/{id}/steps/{step}/answer") {
      state.body = after;
      return { body: { as_of_seq: 2, operation: after.operation, effect } };
    }
    return { status: 200, body: {} };
  };
}

describe("a security event's confirmation question", () => {
  it("shows the two answers and an optional note, and nothing about a written answer", async () => {
    mockApi(hub({ body: asking(true) }, answered("yes", "x"), "dismissed"));
    const { container } = renderAt(at, routes);
    const card = (await screen.findByText(QUESTION)).closest("section")!;
    expect(within(card).getByRole("button", { name: "Yes, this was me" })).toBeEnabled();
    expect(within(card).getByRole("button", { name: "No, I didn't do this" })).toBeEnabled();
    expect(within(card).getByLabelText(/Note \(optional\)/)).toBeInTheDocument();
    expect(within(card).queryByLabelText(/Your answer/)).not.toBeInTheDocument();
    const results = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
    expect(results.violations).toEqual([]);
  });

  it("keeps the written answer for an ordinary question", async () => {
    mockApi(hub({ body: asking(false) }, answered("yes", "x"), "dismissed"));
    renderAt(at, routes);
    expect(await screen.findByLabelText(/Your answer/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Yes, this was me" })).not.toBeInTheDocument();
  });

  it("sends the pick with its note and shows the outcome in place, without a reload", async () => {
    const state = { body: asking(true) };
    const { post } = mockApi(
      hub(state, answered("yes", "Yes, this was me: for the demo"), "dismissed"),
    );
    renderAt(at, routes);
    await userEvent.type(await screen.findByLabelText(/Note \(optional\)/), "for the demo");
    await userEvent.click(screen.getByRole("button", { name: "Yes, this was me" }));

    const sent = post.mock.calls.find(([path]) => String(path).endsWith("/answer"));
    expect(sent?.[1]).toMatchObject({ body: { choice: "yes", text: "for the demo" } });
    const line = await screen.findByRole("region", { name: "Your answer" });
    expect(line).toHaveTextContent("Yes, this was me: for the demo");
    expect(line).toHaveTextContent("The incident is closed as expected.");
  });

  it("says a No leaves the incident open", async () => {
    mockApi(hub({ body: asking(true) }, answered("no", "No, I didn't do this"), "escalated"));
    renderAt(at, routes);
    await userEvent.click(await screen.findByRole("button", { name: "No, I didn't do this" }));
    const line = await screen.findByRole("region", { name: "Your answer" });
    expect(line).toHaveTextContent("The incident stays open");
  });

  it("cannot be answered while the operation is paused", async () => {
    const body = asking(true);
    mockApi(
      hub({ body: { ...body, operation: { ...body.operation, status: "paused" } } }, body, ""),
    );
    renderAt(at, routes);
    const yes = await screen.findByRole("button", { name: "Yes, this was me" });
    expect(yes).toBeDisabled();
    expect(yes).toHaveAccessibleDescription("Resume the operation before answering.");
  });
});
