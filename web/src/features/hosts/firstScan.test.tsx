import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { FirstScanReview } from "../../api/hooks/firstScan";
import { calls, resetApi, route } from "../../test/apiMock";
import { nas } from "../../test/fixtures";
import { renderAt } from "../../test/render";
import { FirstScanPage } from "./FirstScanPage";

vi.mock("../../api/client", () => import("../../test/apiMock"));

const REVIEW = "GET /api/v1/hosts/{name}/first-scan";
const DECIDE = "POST /api/v1/incidents/{id}/first-scan-decision";
const ACCEPT = "POST /api/v1/hosts/{name}/first-scan/accept-known";

function incident(id: string, check: string, title: string, severity: string) {
  return { ...nas, id, check, title, severity, status: "open" } as never;
}

const review: FirstScanReview = {
  host: "nas",
  waiting: 2,
  known_unreviewed: 1,
  groups: [
    {
      class: "real",
      findings: [
        {
          class: "real",
          waiting: true,
          incident: incident("i-1", "unit.failed", "smartd failed", "warning"),
        },
        {
          class: "real",
          waiting: true,
          incident: incident("i-2", "security.sudo_failure", "sudo failed", "warning"),
        },
      ],
    },
  ],
  known: [
    {
      rule_id: "r-1",
      check: "security.new_port",
      target: "0.0.0.0:22/tcp",
      note: "Found on first run (not reviewed)",
      reviewed: false,
      rebaselined: false,
    },
  ],
};

beforeEach(() => {
  resetApi();
  route(REVIEW, () => review);
});

function show() {
  renderAt("/hosts/nas/review", "/hosts/:name/review", <FirstScanPage />);
}

describe("the first-scan review page", () => {
  it("lists_findings_and_the_known_group_without_hiding_either", async () => {
    show();
    expect(await screen.findByText("smartd failed")).toBeVisible();
    expect(screen.getByText("2 findings waiting for your decision.")).toBeVisible();
    expect(screen.getByText(/Listener 0.0.0.0:22\/tcp/)).toBeVisible();
  });

  it("keeping_a_finding_as_a_problem_sends_the_problem_decision", async () => {
    const user = userEvent.setup();
    route(DECIDE, () => ({}));
    show();
    await screen.findByText("smartd failed");
    await user.click(screen.getAllByRole("button", { name: "It is a problem" })[0] as HTMLElement);
    await waitFor(() => expect(calls.some((c) => c.route === DECIDE)).toBe(true));
    const call = calls.find((c) => c.route === DECIDE);
    expect(call?.init.body).toEqual({ decision: "problem" });
    expect(call?.init.params?.path).toEqual({ id: "i-1" });
  });

  it("expected_needs_a_note_and_a_security_check_asks_for_the_password", async () => {
    const user = userEvent.setup();
    route(DECIDE, () => ({}));
    show();
    await screen.findByText("sudo failed");
    await user.click(screen.getAllByRole("button", { name: "It is expected" })[1] as HTMLElement);
    const dialog = await screen.findByRole("dialog");
    const confirm = within(dialog).getByRole("button", { name: "Mark as expected" });
    expect(confirm).toHaveAttribute("aria-disabled", "true");
    await user.type(within(dialog).getByLabelText(/Why is this expected/), "sudo is tested here");
    await user.click(confirm);
    const prompt = await screen.findByLabelText("Password");
    await user.type(prompt, "secret");
    await user.click(screen.getByRole("button", { name: "Mark as expected" }));
    await waitFor(() => expect(calls.some((c) => c.route === DECIDE)).toBe(true));
    expect(calls.find((c) => c.route === DECIDE)?.init.body).toMatchObject({
      decision: "expected",
      note: "sudo is tested here",
      password: "secret",
    });
  });

  it("marking_the_known_group_expected_posts_to_accept_known", async () => {
    const user = userEvent.setup();
    route(ACCEPT, () => ({ accepted: 1 }));
    show();
    await user.click(await screen.findByRole("button", { name: "Mark all as expected" }));
    await waitFor(() => expect(calls.some((c) => c.route === ACCEPT)).toBe(true));
  });
});
