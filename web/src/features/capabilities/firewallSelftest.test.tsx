import { screen } from "@testing-library/react";
import { resetApi, route } from "../../test/apiMock";
import { renderAt } from "../../test/render";
import { FirewallSelftestLine, clockOf } from "./FirewallSelftestLine";

vi.mock("../../api/client", () => import("../../test/apiMock"));

const ROUTE = "GET /api/v1/hosts/{name}/firewall-selftest";
const base = { since: null, at: null, clock: null, expected_minutes: 2, reason: null };

beforeEach(() => {
  resetApi();
});

function show() {
  return renderAt("/x", "/x", <FirewallSelftestLine host="kuker" />);
}

test("firewall_selftest_running_says_since_when_and_that_only_the_firewall_waits", async () => {
  const since = "2026-11-28T12:04:10Z";
  route(ROUTE, () => ({ ...base, state: "running", since, clock: "12:04" }));
  show();
  expect(await screen.findByText("Running")).toBeVisible();
  expect(
    screen.getByText(
      `running since ${clockOf(since)} (usually about 2 minutes); only the firewall actions wait for it`,
    ),
  ).toBeVisible();
});

test("firewall_selftest_failed_passed_and_unknown_each_read_in_words", async () => {
  route(ROUTE, () => ({
    ...base,
    state: "failed",
    at: "2026-11-28T12:06:00Z",
    reason: "3 packets leaked",
  }));
  const failed = show();
  expect(await screen.findByText(/failed: 3 packets leaked/)).toBeVisible();
  failed.unmount();
  route(ROUTE, () => ({ ...base, state: "passed", at: "2026-11-28T12:06:00Z" }));
  const passed = show();
  expect(await screen.findByText("Passed")).toBeVisible();
  passed.unmount();
  route(ROUTE, () => ({ ...base, state: "unknown" }));
  show();
  expect(await screen.findByText("not reported by this host's agent")).toBeVisible();
});
