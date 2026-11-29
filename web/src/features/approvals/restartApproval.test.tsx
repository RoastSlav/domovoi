import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { calls, resetApi, route } from "../../test/apiMock";
import { execution, PLAN_HASH } from "../../test/operationFixtures";
import { renderAt } from "../../test/render";
import { ApprovalCard } from "./ApprovalCard";

vi.mock("../../api/client", () => import("../../test/apiMock"));

const APPROVE = "POST /api/v1/operations/{id}/steps/{step}/approve";

const restart = () =>
  execution({
    contract: "container.restart",
    target: "plex",
    args: { container: "plex" },
    risk: "write",
  });

beforeEach(resetApi);

describe("approving a proposed container restart", () => {
  it("a_container_restart_needs_the_password_and_the_container_name_typed", async () => {
    const user = userEvent.setup();
    route(APPROVE, () => ({}));
    renderAt(
      "/",
      "/",
      <ApprovalCard
        source={{ kind: "step", operationId: "op-1", execution: restart() }}
        host="nas"
      />,
    );

    await user.click(await screen.findByRole("button", { name: "Approve" }));
    const dialog = await screen.findByRole("dialog");
    const confirm = within(dialog).getByRole("button", { name: "Approve" });
    expect(confirm).toHaveAttribute("aria-disabled", "true");
    await user.type(within(dialog).getByLabelText(/Type .* to confirm/), "plex");
    expect(confirm, "the password is still missing").toHaveAttribute("aria-disabled", "true");
    await user.type(within(dialog).getByLabelText("Your password"), "correct horse");
    expect(confirm).not.toHaveAttribute("aria-disabled", "true");

    await user.click(confirm);
    await waitFor(() => expect(calls.filter((call) => call.route === APPROVE)).toHaveLength(1));
    expect(calls.find((call) => call.route === APPROVE)?.init.body).toEqual({
      plan_hash: PLAN_HASH,
      confirm_text: "plex",
      password: "correct horse",
    });
  });
});
