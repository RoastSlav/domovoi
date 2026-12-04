import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "../../api/client";
import { AttentionPage } from "./AttentionPage";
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
} from "./testing";

vi.mock("../../api/client", async (original) => ({
  ...(await original<typeof import("../../api/client")>()),
  api: { GET: vi.fn(), POST: vi.fn() },
}));

const approval = operation("op-approve", "waiting_approval", { goal: "Restart container plex" });

const busyHub: FakeHub = {
  "/api/v1/hosts": [
    host("nas"),
    host("tyron"),
    host("kuker", { connected: false, last_seen: minutes(-90) }),
  ],
  "/api/v1/operations": ({ status }) =>
    page(
      status === "waiting_approval"
        ? [approval]
        : status === "paused"
          ? [operation("op-paused", "paused", { pause_reason: { type: "manual" } })]
          : [],
    ),
  "/api/v1/operations/{id}": approvalDetail(approval, 42),
  "/api/v1/incidents": page([
    incident("inc-crit", "critical", { title: "Disk /srv is 92% full" }),
    incident("inc-warn", "warning", { title: "Load is high" }),
  ]),
  "/api/v1/advisories": [
    {
      id: "adv1",
      kind: "stale_image",
      title: "Image is old",
      detail: "Pull it",
      created_at: minutes(-5),
    },
  ],
};

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

function headings() {
  return screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
}

describe("AttentionPage", () => {
  it("says it is loading while the hub has not answered", () => {
    serve(api, { "/api/v1/hosts": "never" });
    renderPage(<AttentionPage />);
    expect(screen.getByRole("status")).toHaveTextContent("Gathering what needs you");
  });

  it("shows a load error with a retry instead of an empty list", async () => {
    serve(api, { "/api/v1/hosts": { status: 500 } });
    renderPage(<AttentionPage />);
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("The hub broke");
    expect(within(alert).getByRole("button", { name: "Try again" })).toBeInTheDocument();
    expect(screen.queryByText("Nothing needs you.")).not.toBeInTheDocument();
  });

  it("says nothing needs you and links home when the list is empty", async () => {
    serve(api, { "/api/v1/hosts": [host("nas")], "/api/v1/incidents": page([]) });
    renderPage(<AttentionPage />);
    expect(await screen.findByRole("heading", { name: "Nothing needs you." })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Back to Home" })).toHaveAttribute("href", "/");
  });

  it("groups everything by urgency with the approval deadline and a button that only navigates", async () => {
    serve(api, busyHub);
    const { container } = renderPage(<AttentionPage />);
    expect(await screen.findByRole("heading", { name: "Six things wait for you." })).toBeVisible();
    expect(headings()).toEqual([
      "Approvals1",
      "Critical incidents1",
      "Offline hosts1",
      "Paused operations1",
      "Warning incidents1",
      "Advisories1",
    ]);
    const approvals = screen.getByRole("list", { name: "Approvals" });
    expect(await within(approvals).findByText("42 min")).toBeInTheDocument();
    expect(within(approvals).getByText(/Expires in/)).toBeInTheDocument();

    const results = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
    expect(results.violations).toEqual([]);

    await userEvent.click(within(approvals).getByRole("button", { name: /Review plan/ }));
    expect(screen.getByTestId("where")).toHaveTextContent("/operations/op-approve");
    expect(api.POST).not.toHaveBeenCalled();
  });

  it("filters by host and by kind", async () => {
    serve(api, busyHub);
    renderPage(<AttentionPage />);
    await screen.findByRole("heading", { name: "Six things wait for you." });

    await userEvent.selectOptions(screen.getByLabelText("Kind"), "approval");
    expect(headings()).toEqual(["Approvals1"]);
    await userEvent.selectOptions(screen.getByLabelText("Host"), "tyron");
    expect(screen.getByText(/Nothing matches these filters/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Show everything" }));
    expect(headings()).toHaveLength(6);
  });

  it("offers only the kinds that wait, with how many, on the chosen host", async () => {
    serve(api, busyHub);
    renderPage(<AttentionPage />);
    await screen.findByRole("heading", { name: "Six things wait for you." });
    const offered = () =>
      within(screen.getByLabelText("Kind"))
        .getAllByRole("option")
        .map((o) => o.textContent);
    expect(offered()).toContain("Approvals (1)");

    await userEvent.selectOptions(screen.getByLabelText("Host"), "tyron");
    expect(offered()).toEqual(["Everything", "Critical incidents (1)", "Warning incidents (1)"]);
  });

  it("opens on one kind when the address names it", async () => {
    serve(api, busyHub);
    renderPage(<AttentionPage />, "/attention?kind=advisory");
    await screen.findByRole("heading", { name: "Six things wait for you." });
    expect(headings()).toEqual(["Advisories1"]);
    expect(screen.getByLabelText("Kind")).toHaveValue("advisory");
  });
});
