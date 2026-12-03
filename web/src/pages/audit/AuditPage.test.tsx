import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Schemas } from "../../api/client";
import { host } from "../hosts/testing";
import { mockApi, renderAt } from "../incidents/testing";
import { AuditPage } from "./AuditPage";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const routes = [{ path: "/audit", element: <AuditPage /> }];
const now = new Date().toISOString();
const me = "user:01a233e7-1e35-714e-b42b-8943015e0b62";

function entry(seq: number, over: Partial<Schemas["AuditRowDto"]> = {}): Schemas["AuditRowDto"] {
  return {
    seq,
    at: now,
    actor: me,
    kind: "note.created",
    subject: `note:n${seq}`,
    detail: '{"title":"Who to call"}',
    detail_truncated: false,
    hash: "ab".repeat(32),
    ...over,
  };
}

function check(status: "intact" | "broken", scope = "recent") {
  return {
    scope,
    recent_limit: 10000,
    checked_at: new Date().toISOString(),
    anchor: { install_id: "i", anchor_hash: "cd".repeat(32) },
    head: { seq: 9, hash: "ab".repeat(32) },
    chained:
      status === "intact"
        ? { status, checked: 9, head_seq: 9, head_hash: "ab".repeat(32) }
        : {
            status,
            checked: 9,
            first_broken_seq: 4,
            break_reason: "hash_mismatch",
            break_text: "hash mismatch",
          },
  };
}

const rows = [
  entry(9, {
    kind: "package.installed",
    actor: "system:packages",
    subject: "package:nginx",
    detail: '{"host":"id-nas","package":"nginx","version":"1.2"}',
  }),
  ...[8, 7, 6, 5].map((seq) => entry(seq, { kind: "policy.draft_saved", subject: "policy:p" })),
  entry(4, {
    kind: "execution.failed",
    actor: "system:operations",
    detail: '{"operation":"op-1","contract":"unit.restart"}',
  }),
];

function serve(status: "intact" | "broken" = "intact") {
  return mockApi((path, init) => {
    if (path === "GET /api/v1/hosts") return { body: [host("nas"), host("pi")] };
    if (path === "GET /api/v1/audit/verification") {
      const scope = (init as { params: { query: { scope: string } } }).params.query.scope;
      return { body: check(status, scope) };
    }
    if (path === "GET /api/v1/audit") return { body: { items: rows, next_cursor: null } };
    return { status: 404, body: { error: "not_found", message: path, issues: [] } };
  });
}

describe("Audit page", () => {
  it("shows the record in words, folds look-alikes and opens an entry in place", async () => {
    serve();
    const { container } = renderAt("/audit", routes);
    expect(await screen.findByText("Unchanged")).toBeTruthy();
    expect(screen.getByText(/newest 9 entries chain back unchanged/)).toBeTruthy();
    expect(await screen.findByRole("button", { name: "Installed nginx" })).toBeTruthy();
    expect(screen.getByRole("link", { name: /nas/ }).getAttribute("href")).toBe("/hosts/nas");
    expect(screen.getByRole("link", { name: "nginx" }).getAttribute("href")).toBe(
      "/packages/nginx/1.2",
    );
    expect(screen.getByRole("button", { name: "4 policy entries" })).toBeTruthy();
    expect(screen.getByText("Saved the policy draft ×4")).toBeTruthy();
    expect(screen.getByRole("button", { name: "unit.restart ran and failed" })).toBeTruthy();

    const open = screen.getByRole("button", { name: "Installed nginx" });
    await userEvent.click(open);
    expect(open.getAttribute("aria-expanded")).toBe("true");
    const detail = screen.getByRole("region", { name: "Entry details" });
    expect(within(detail).getByText("package.installed")).toBeTruthy();
    expect(within(detail).getByText("#9")).toBeTruthy();
    expect(within(detail).getAllByText("nas").length).toBeGreaterThan(0);

    const results = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });

  it("asks the hub with the host's id and keeps the filters in the address", async () => {
    const api = serve();
    renderAt("/audit?host=nas&who=domovoi&area=package", routes);
    await screen.findByRole("button", { name: "Installed nginx" });
    await waitFor(() => {
      const query = api.get.mock.calls
        .filter(([p]) => p === "/api/v1/audit")
        .map(([, init]) => (init as { params: { query: Record<string, unknown> } }).params.query)
        .at(-1);
      expect(query).toMatchObject({ host: "id-nas", who: "domovoi", group: "package" });
    });
    expect(screen.getByRole("button", { name: "Clear filters" })).toBeTruthy();
  });

  it("checks everything on request and says when the chain is broken", async () => {
    serve();
    renderAt("/audit", routes);
    await userEvent.click(await screen.findByRole("button", { name: "Check everything" }));
    expect(await screen.findByText(/All 9 entries since the start/)).toBeTruthy();
    cleanup();

    serve("broken");
    renderAt("/audit", routes);
    expect(await screen.findByText("Changed")).toBeTruthy();
    expect(
      screen.getByText(/Entry #4 does not match what was written \(hash mismatch\)/),
    ).toBeTruthy();
  });

  it("says when nothing matches and offers to clear", async () => {
    mockApi((path) => {
      if (path === "GET /api/v1/hosts") return { body: [host("nas")] };
      if (path === "GET /api/v1/audit/verification") return { body: check("intact") };
      return { body: { items: [], next_cursor: null } };
    });
    renderAt("/audit?q=zzz", routes);
    expect(await screen.findByText("Nothing matches")).toBeTruthy();
    expect(screen.getAllByRole("button", { name: "Clear filters" }).length).toBeGreaterThan(0);
  });
});
