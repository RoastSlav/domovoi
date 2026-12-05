import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Schemas } from "../../api/client";
import { IncidentPage } from "./IncidentPage";
import { detail, incident, mockApi, renderAt } from "./testing";

const routes = [{ path: "/incidents/:id", element: <IncidentPage /> }];

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function hub(body: Schemas["IncidentDetail"], post: Record<string, unknown> = {}) {
  return (path: string) => {
    if (path === "GET /api/v1/incidents/{id}") return { body };
    if (path === "GET /api/v1/incidents/{id}/similar-operations")
      return { body: { as_of_seq: 1, label: "", items: [] } };
    if (path === "GET /api/v1/incidents/{id}/followups") return { body: { turns: [] } };
    if (path in post) return post[path] as { status: number; body?: unknown };
    return { status: 204 };
  };
}

describe("IncidentPage", () => {
  it("shows loading while the incident is on its way", () => {
    mockApi(() => new Promise(() => {}));
    renderAt("/incidents/inc-1", routes);
    expect(screen.getByRole("status")).toHaveTextContent("Loading the incident");
  });

  it("shows a missing incident as an error, not a blank page", async () => {
    mockApi(() => ({ status: 404, body: { error: "not_found", message: "no incident" } }));
    renderAt("/incidents/inc-1", routes);
    expect(await screen.findByRole("alert")).toHaveTextContent("It is not there any more.");
  });

  it("shows the header, the card, an empty work list and the timeline", async () => {
    mockApi(hub(detail()));
    renderAt("/incidents/inc-1", routes);
    expect(
      await screen.findByRole("heading", { level: 1, name: "Disk /var is 93% full" }),
    ).toBeInTheDocument();
    expect(screen.getByText("The /var disk is filling up")).toBeInTheDocument();
    expect(screen.getByText("Vacuum the journal to 500 MB")).toBeInTheDocument();
    expect(screen.getByText("No operations on this incident yet.")).toBeInTheDocument();
    expect(screen.getByText("disk.usage fired at 93%")).toBeInTheDocument();
    expect(
      await screen.findByText("Nothing like this has been fixed on this host before."),
    ).toBeInTheDocument();
  });

  it("disables commands the state does not allow and says why", async () => {
    mockApi(hub(detail(incident({ status: "acked" }))));
    renderAt("/incidents/inc-1", routes);
    const ack = await screen.findByRole("button", { name: "Acknowledge" });
    expect(ack).toBeDisabled();
    expect(ack).toHaveAttribute("aria-description", "You already acknowledged it.");
    expect(screen.getByRole("button", { name: "Mute…" })).toBeEnabled();
  });

  it("offers neither asking nor investigating on a hub without the model", async () => {
    const body = detail();
    mockApi((path: string) =>
      path === "GET /api/v1/incidents/{id}/followups"
        ? { status: 503, body: { error: "unavailable", message: "no model" } }
        : hub(body)(path),
    );
    renderAt("/incidents/inc-1", routes);
    const investigate = await screen.findByRole("button", { name: "Investigate again" });
    await vi.waitFor(() => expect(investigate).toBeDisabled());
    expect(investigate).toHaveAttribute(
      "aria-description",
      "The model is not set up on this hub, so there is nobody to investigate.",
    );
    expect(screen.getByRole("button", { name: "Ask" })).toBeDisabled();
  });

  it("names the owner as you in the earlier questions, never by account id", async () => {
    const body = detail();
    const turn = {
      question: "Is it safe to wait?",
      answer: "Yes, until morning.",
      asked_by: "user:01a233e7-1e35-714e",
      at: new Date().toISOString(),
    };
    mockApi((path: string) =>
      path === "GET /api/v1/incidents/{id}/followups"
        ? { body: { turns: [turn] } }
        : hub(body)(path),
    );
    renderAt("/incidents/inc-1", routes);
    const earlier = await screen.findByRole("list", { name: "Questions and answers" });
    expect(earlier).toHaveTextContent(/You/);
    expect(earlier).not.toHaveTextContent("user:");
    expect(earlier).toHaveTextContent("Yes, until morning.");
  });

  it("shows the question and the Operator working the moment a question is asked", async () => {
    const body = detail();
    mockApi((path: string) => {
      if (path === "GET /api/v1/incidents/{id}/followups") return { body: { turns: [] } };
      // The answer never comes in this test.
      if (path === "POST /api/v1/incidents/{id}/ask") return new Promise(() => {}) as never;
      return hub(body)(path);
    });
    renderAt("/incidents/inc-1", routes);
    await userEvent.type(await screen.findByLabelText("Your question"), "Why now?{Enter}");
    const thread = await screen.findByRole("list", { name: "Questions and answers" });
    expect(thread).toHaveTextContent("Why now?");
    expect(screen.getByRole("status", { name: "The Operator is working" })).toBeInTheDocument();
  });

  it("acknowledges and reports the result next to the buttons", async () => {
    const { post } = mockApi(hub(detail()));
    renderAt("/incidents/inc-1", routes);
    await userEvent.click(await screen.findByRole("button", { name: "Acknowledge" }));
    expect(await screen.findByText(/^Acknowledged\./)).toBeInTheDocument();
    expect(post.mock.calls[0]?.[0]).toBe("/api/v1/incidents/{id}/ack");
  });

  it("asks for the password when a security finding becomes a known condition", async () => {
    mockApi(hub(detail(incident({ check: "security.new_port", target: "tcp/8080" }))));
    renderAt("/incidents/inc-1", routes);
    await userEvent.click(await screen.findByRole("button", { name: "Dismiss as expected…" }));
    const form = screen.getByRole("form", { name: "Dismiss as expected" });
    expect(within(form).queryByLabelText("Your password")).not.toBeInTheDocument();
    await userEvent.click(within(form).getByRole("checkbox"));
    expect(within(form).getByLabelText(/Your password/)).toBeInTheDocument();
  });

  it("starts the dismiss reason from what the owner answered the investigation", async () => {
    const answer = {
      question: "Was this you?",
      text: "yes i did",
      choice: null,
      at: new Date().toISOString(),
    };
    const operation = { id: "op-1", kind: "investigate", answer } as Schemas["OperationSummaryDto"];
    mockApi(hub(detail(incident({ check: "security.new_port" }), { operations: [operation] })));
    renderAt("/incidents/inc-1", routes);
    await userEvent.click(await screen.findByRole("button", { name: "Dismiss as expected…" }));
    const form = screen.getByRole("form", { name: "Dismiss as expected" });
    const reason = within(form).getByLabelText(/Why is this expected/);
    expect(reason).toHaveValue('You answered the investigation: "yes i did"');
    await userEvent.clear(reason);
    await userEvent.type(reason, "mine");
    expect(reason).toHaveValue("mine");
  });

  it("offers the first-scan decision for an undecided first-scan finding", async () => {
    mockApi(hub(detail(incident({ first_scan: true }))));
    renderAt("/incidents/inc-1", routes);
    expect(await screen.findByRole("button", { name: "It is a problem" })).toBeInTheDocument();
  });
});
