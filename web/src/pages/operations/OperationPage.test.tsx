import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Schemas } from "../../api/client";
import { OperationPage } from "./OperationPage";
import { detail, execution, hosts, mockApi, renderAt, traces } from "./testing";

const routes = [{ path: "/operations/:id", element: <OperationPage /> }];

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function hub(body: Schemas["OperationDetailDto"], post: Record<string, unknown> = {}) {
  return (path: string) => {
    if (path === "GET /api/v1/hosts") return { body: hosts };
    if (path === "GET /api/v1/operations/{id}") return { body };
    if (path === "GET /api/v1/operations/{id}/similar")
      return { body: { as_of_seq: 1, label: "historical evidence, not authorization", items: [] } };
    if (path === "GET /api/v1/operations/{id}/steps/{step}") {
      const step = body.trace.steps[1]!;
      return {
        body: {
          ...step,
          operation_id: "x",
          ordinal: 2,
          created_at: step.started_at ?? "",
          intent: {},
          output: "plex exited 3 times",
        },
      };
    }
    if (path in post) return post[path] as { status: number; body?: unknown };
    return { status: 200, body: {} };
  };
}

const at = (name: keyof typeof traces) => `/operations/${traces[name].operation.id}`;

describe("OperationPage", () => {
  it("shows what waits for approval first, with exactly what would run", async () => {
    mockApi(hub(detail("waiting")));
    const { container } = renderAt(at("waiting"), routes);
    const card = (await screen.findByText("Needs your approval")).closest("section")!;
    expect(within(card).getByText("skill.restart_container")).toBeInTheDocument();
    expect(within(card).getByText("Changes the host")).toBeInTheDocument();
    expect(within(card).getByText(/^a1b2c3d4e5f6…$/)).toBeInTheDocument();
    expect(within(card).getByText("A person has to approve this")).toBeInTheDocument();
    // The waiting trace's plan has no summary, so there is no model text to show.
    expect(within(card).queryByText("The model's reason")).not.toBeInTheDocument();
    const results = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
    expect(results.violations).toEqual([]);
  });

  it("approves with the full plan hash it showed", async () => {
    const { post } = mockApi(hub(detail("waiting")));
    renderAt(at("waiting"), routes);
    await userEvent.click(await screen.findByRole("button", { name: "Approve" }));
    expect(await screen.findByText(/^Approved\./)).toBeInTheDocument();
    const [path, init] = post.mock.calls.at(-1)!;
    expect(path).toBe("/api/v1/operations/{id}/steps/{step}/approve");
    expect((init as { body: { plan_hash: string } }).body.plan_hash).toBe(execution().plan_hash);
  });

  it("shows what became of an approval where its card was", async () => {
    let state = "awaiting_approval";
    const base = hub(detail("waiting"));
    mockApi((path) =>
      path === "GET /api/v1/operations/{id}"
        ? { body: detail("waiting", { executions: [execution({ state })] }) }
        : path === "POST /api/v1/operations/{id}/steps/{step}/approve"
          ? ((state = "dispatched"), { body: execution({ state }) })
          : base(path),
    );
    renderAt(at("waiting"), routes);
    await userEvent.click(await screen.findByRole("button", { name: "Approve" }));
    const note = await screen.findByRole("region", { name: "Your decision" });
    expect(note).toHaveTextContent(/You approved restart_container on nas/);
    expect(within(note).getByText("Sent to the host")).toBeInTheDocument();
    expect(screen.queryByText("Needs your approval")).not.toBeInTheDocument();
  });

  it("asks for the name and the password before approving a restart", async () => {
    const restart = execution({ contract: "container.restart", args: { container: "plex" } });
    mockApi(hub(detail("waiting", { executions: [restart] })));
    renderAt(at("waiting"), routes);
    const approve = await screen.findByRole("button", { name: "Approve" });
    expect(approve).toBeDisabled();
    await userEvent.type(screen.getByLabelText(/Type the name/), "plex");
    expect(approve).toHaveAttribute("aria-description", "Enter your password.");
    await userEvent.type(screen.getByLabelText(/^Your password/), "secret");
    expect(approve).toBeEnabled();
  });

  it("does not offer approval while the operation is paused, but still offers deny", async () => {
    mockApi(
      hub(detail("waiting", { operation: { status: "paused", pause_reason: { type: "manual" } } })),
    );
    renderAt(at("waiting"), routes);
    expect(await screen.findByRole("button", { name: "Approve" })).toHaveAttribute(
      "aria-description",
      "Resume the operation before approving.",
    );
    expect(screen.getByRole("button", { name: "Deny" })).toBeEnabled();
  });

  it("asks the owner to look at the host after an unknown outcome", async () => {
    mockApi(hub(detail("unknown")));
    renderAt(at("unknown"), routes);
    expect(await screen.findByText(/nobody knows whether it did/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "I checked the host" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Resume" })).toBeInTheDocument();
  });

  it("asks for a higher limit before resuming after a spent budget", async () => {
    mockApi(hub(detail("budget")));
    renderAt(at("budget"), routes);
    await userEvent.click(await screen.findByRole("button", { name: "Resume…" }));
    expect(screen.getByRole("button", { name: "Raise and resume" })).toHaveAttribute(
      "aria-description",
      "Enter a limit above 1.",
    );
  });

  it("says a cancel does not recall an action already sent", async () => {
    mockApi(hub(detail("retry")));
    renderAt(at("retry"), routes);
    await userEvent.click(await screen.findByRole("button", { name: "Cancel operation…" }));
    expect(screen.getByText(/already sent to a host is not recalled/)).toBeInTheDocument();
  });

  it("draws every step, and opens one beside the steps with its output", async () => {
    mockApi(hub(detail("retry")));
    renderAt(at("retry"), routes);
    const graph = await screen.findByRole("group", { name: /steps as a graph/ });
    expect(within(graph).getAllByRole("button")).toHaveLength(traces.retry.steps.length);
    await userEvent.click(within(graph).getAllByRole("button", { name: /^Approval/ })[0]!);
    expect(await screen.findByText("plex exited 3 times")).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 2, name: "Approval" })).toBeInTheDocument();
  });

  it("shows the same steps as a timeline", async () => {
    mockApi(hub(detail("retry")));
    renderAt(at("retry"), routes);
    await userEvent.click(await screen.findByRole("radio", { name: "Timeline" }));
    const list = screen.getByRole("list", { name: /steps in order/ });
    expect(within(list).getByText("Cycle 2")).toBeInTheDocument();
    expect(within(list).getAllByRole("button")).toHaveLength(traces.retry.steps.length);
  });

  it("says why a finished operation ended, and says nothing while it runs", async () => {
    mockApi(hub(detail("success", { operation: { end_reason: "no investigation needed" } })));
    renderAt(at("success"), routes);
    expect(await screen.findByText("Why it ended")).toBeInTheDocument();
    expect(screen.getByText("no investigation needed")).toBeInTheDocument();
    cleanup();
    mockApi(hub(detail("retry", { operation: { end_reason: "stale text" } })));
    renderAt(at("retry"), routes);
    await screen.findByText("Running for");
    expect(screen.queryByText("Why it ended")).not.toBeInTheDocument();
  });

  it("shows a missing operation as an error, not a blank page", async () => {
    mockApi((path) =>
      path === "GET /api/v1/hosts"
        ? { body: hosts }
        : { status: 404, body: { error: "not_found", message: "no" } },
    );
    renderAt(at("waiting"), routes);
    expect(await screen.findByRole("alert")).toHaveTextContent("It is not there any more.");
  });
});
