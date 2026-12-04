import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, describe, expect, it, vi } from "vitest";
import { AddHostPage } from "./AddHostPage";
import { HostPage } from "./HostPage";
import { HostsPage } from "./HostsPage";
import { host, invite, mockApi, noHelper, renderAt } from "./testing";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const listRoutes = [{ path: "/hosts", element: <HostsPage /> }];

describe("HostsPage", () => {
  it("lists every host with its state, and links each to its page", async () => {
    mockApi((path) =>
      path === "GET /api/v1/hosts"
        ? {
            body: [
              host("nas", { open_incidents: 1 }),
              host("pi", { connected: false, last_seen: null }),
            ],
          }
        : { body: noHelper },
    );
    const { container } = renderAt("/hosts", listRoutes);
    const nas = (await screen.findByRole("link", { name: "nas" })).closest("tr")!;
    expect(nas.querySelector("a")).toHaveAttribute("href", "/hosts/nas");
    expect(within(nas).getByText("1 open incident")).toBeInTheDocument();
    const pi = screen.getByRole("link", { name: "pi" }).closest("tr")!;
    expect(within(pi).getAllByText("Offline").length).toBeGreaterThan(0);
    const results = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
    expect(results.violations).toEqual([]);
  });

  it("filters to the hosts that are offline", async () => {
    mockApi((path) =>
      path === "GET /api/v1/hosts"
        ? { body: [host("nas"), host("pi", { connected: false })] }
        : { body: noHelper },
    );
    renderAt("/hosts?tab=offline", listRoutes);
    expect(await screen.findByRole("link", { name: "pi" })).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "nas" })).not.toBeInTheDocument();
  });

  it("offers to add the first host when there are none", async () => {
    mockApi(() => ({ body: [] }));
    renderAt("/hosts", listRoutes);
    expect(await screen.findByText("No hosts yet")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Add your first host" })).toBeInTheDocument();
  });
});

const addRoutes = [{ path: "/hosts/new", element: <AddHostPage /> }];

describe("Adding a host", () => {
  it("checks the name as it is typed", async () => {
    mockApi(() => ({ body: [] }));
    renderAt("/hosts/new", addRoutes);
    await userEvent.type(await screen.findByLabelText("Host name"), "my nas");
    expect(screen.getByText(/Use lower-case letters, digits and dashes/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Next" })).toBeDisabled();
  });

  it("warns that enrolling again replaces a host's agent", async () => {
    mockApi(() => ({ body: [host("nas")] }));
    renderAt("/hosts/new?host=nas", addRoutes);
    expect(await screen.findByText(/already has an agent/)).toBeInTheDocument();
  });

  it("makes the command, shows the fingerprint, and notices the agent connecting", async () => {
    let connected = false;
    mockApi((path) => {
      if (path === "GET /api/v1/hosts") return { body: [] };
      if (path === "POST /api/v1/hosts/{name}/enrollment") return { body: invite("nas") };
      if (path === "GET /api/v1/hosts/{name}") {
        return {
          body: {
            host: host("nas", { connected, connected_since: new Date().toISOString() }),
            facts: [],
            retired_facts: [],
          },
        };
      }
      return { body: {} };
    });
    renderAt("/hosts/new", addRoutes);
    await userEvent.type(await screen.findByLabelText("Host name"), "nas");
    await userEvent.click(screen.getByRole("button", { name: "Next" }));
    await userEvent.click(screen.getByRole("button", { name: "Make the command" }));
    expect(await screen.findByText(/DOMOVOI_ENROLL_TOKEN=tok-secret-123/)).toBeInTheDocument();
    expect(screen.getByText("2E:52:B0")).toBeInTheDocument();
    connected = true;
    expect(await screen.findByText("nas is connected", {}, { timeout: 4000 })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Open nas" })).toHaveAttribute("href", "/hosts/nas");
  });
});

const hostRoutes = [{ path: "/hosts/:name", element: <HostPage /> }];

const docker = {
  connected: true,
  reported: true,
  engine: "docker",
  endpoint: "",
  available: true,
  locked: false,
  enabled: true,
  choice: null,
  problem: null,
};

function hub(over: Record<string, unknown> = {}) {
  return (path: string) => {
    if (path in over) return over[path] as { status?: number; body?: unknown };
    if (path === "GET /api/v1/hosts/{name}")
      return { body: { host: host("nas"), facts: [], retired_facts: [] } };
    if (path === "GET /api/v1/incidents") return { body: { items: [], as_of_seq: 1 } };
    if (path === "GET /api/v1/advisories") return { body: [] };
    return { status: 404, body: { error: "not_found", message: "no" } };
  };
}

describe("HostPage", () => {
  it("sets the machine icon from the tile, and gives it back to the guess", async () => {
    const api = mockApi(hub({ "PUT /api/v1/hosts/{name}/icon": { body: host("nas") } }));
    renderAt("/hosts/nas", hostRoutes);
    const tile = await screen.findByRole("button", { name: /Machine icon: Server/ });
    await userEvent.click(tile);
    const icons = screen.getByRole("group", { name: "Icons" });
    expect(within(icons).getByRole("button", { name: "Automatic" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    await userEvent.click(within(icons).getByRole("button", { name: "NAS" }));
    expect(api.put).toHaveBeenCalledWith("/api/v1/hosts/{name}/icon", {
      params: { path: { name: "nas" } },
      body: { icon: "nas" },
    });
    await userEvent.click(tile);
    await userEvent.click(screen.getByRole("button", { name: "Automatic" }));
    expect(api.put).toHaveBeenLastCalledWith("/api/v1/hosts/{name}/icon", {
      params: { path: { name: "nas" } },
      body: { icon: null },
    });
  });

  it("names an agent that speaks another protocol and says to upgrade it", async () => {
    mockApi(
      hub({
        "GET /api/v1/hosts/{name}": {
          body: {
            host: host("nas", {
              connected: false,
              protocol_state: "incompatible",
              reported_protocol: "1.1",
            }),
            facts: [],
            retired_facts: [],
          },
        },
      }),
    );
    renderAt("/hosts/nas", hostRoutes);
    expect(await screen.findByText("Upgrade required")).toBeInTheDocument();
    expect(screen.getByText(/Speaks protocol 1.1; this hub speaks 1.2/)).toBeInTheDocument();
  });

  it("revokes the agent only after its name is typed", async () => {
    const { post } = mockApi(
      hub({ "POST /api/v1/hosts/{name}/revoke": { body: { revoked: true } } }),
    );
    renderAt("/hosts/nas", hostRoutes);
    await userEvent.click(await screen.findByRole("button", { name: "Revoke agent…" }));
    const confirm = screen.getByRole("button", { name: "Revoke the agent" });
    expect(confirm).toBeDisabled();
    await userEvent.type(screen.getByLabelText(/Type nas to confirm/), "nas");
    await userEvent.click(confirm);
    expect(await screen.findByText(/^Revoked\./)).toBeInTheDocument();
    expect(post.mock.calls.at(-1)?.[1]).toMatchObject({ body: { confirm: "nas" } });
  });

  it("saves a check override together with the others it already has", async () => {
    const checks = {
      connected: true,
      refused: [],
      checks: [
        {
          key: "disk.free",
          reported: { enabled: true, interval_seconds: 300, thresholds: {} },
          overrides: null,
        },
        {
          key: "kernel.errors",
          reported: { enabled: true, interval_seconds: 60, thresholds: {} },
          overrides: { enabled: false, interval_seconds: null, thresholds: {} },
        },
      ],
    };
    const { put } = mockApi(
      hub({
        "GET /api/v1/hosts/{name}/checks": { body: checks },
        "GET /api/v1/hosts/{name}/docker": { body: docker },
        "PUT /api/v1/hosts/{name}/checks": { body: { delivered: true } },
      }),
    );
    renderAt("/hosts/nas?tab=checks", hostRoutes);
    await userEvent.click(await screen.findByRole("button", { name: "Edit Free disk space" }));
    const form = screen.getByRole("form", { name: "Edit Free disk space" });
    // The agent's own levels show as the fields' placeholders, in plain words with units.
    const warn = within(form).getByRole("textbox", { name: "Warn below" });
    expect(warn).toHaveAttribute("placeholder", "15");
    await userEvent.type(warn, "20");
    await userEvent.click(within(form).getByRole("button", { name: "Save for this host" }));
    const body = (put.mock.calls.at(-1)?.[1] as { body: { overrides: Record<string, unknown> } })
      .body;
    expect(Object.keys(body.overrides).sort()).toEqual(["disk.free", "kernel.errors"]);
    expect(body.overrides["disk.free"]).toMatchObject({ thresholds: { warning_free_pct: 20 } });
  });

  it("refuses a critical level that comes before the warning level", async () => {
    mockApi(
      hub({
        "GET /api/v1/hosts/{name}/checks": {
          body: {
            connected: true,
            refused: [],
            checks: [{ key: "temperature.cpu", reported: null, overrides: null }],
          },
        },
        "GET /api/v1/hosts/{name}/docker": { body: docker },
      }),
    );
    renderAt("/hosts/nas?tab=checks&check=temperature.cpu", hostRoutes);
    const form = await screen.findByRole("form", { name: "Edit CPU temperature" });
    await userEvent.type(within(form).getByRole("textbox", { name: "Critical at" }), "70");
    expect(
      within(form).getByText("The critical level must be at or above the warning level."),
    ).toBeInTheDocument();
    expect(within(form).getByRole("button", { name: "Save for this host" })).toBeDisabled();
  });

  it("pins the helper key only with the whole fingerprint and the password", async () => {
    const pinnable = {
      ...noHelper,
      key_state: "not_pinned",
      helper: { state: "ok", ops: [], reason: null },
      received_key: {
        fingerprint: "ab".repeat(32),
        fingerprint_groups: "abab abab",
        key_id: "abab",
      },
    };
    mockApi(
      hub({
        "GET /api/v1/hosts/{name}/helper": { body: pinnable },
        "GET /api/v1/knowledge/hosts/{name}/management-paths": {
          body: { host: "nas", coverage_available: false, paths: [] },
        },
        "GET /api/v1/hosts/{name}/containment": { body: { available: false, blocks: [] } },
        "GET /api/v1/hosts/{name}/firewall-selftest": {
          body: { state: "unknown", expected_minutes: 2 },
        },
      }),
    );
    renderAt("/hosts/nas?tab=safety", hostRoutes);
    await userEvent.click(await screen.findByRole("button", { name: "Pin this key…" }));
    const pin = screen.getByRole("button", { name: "Pin the key" });
    expect(pin).toHaveAttribute("aria-description", "Type the whole fingerprint.");
    await userEvent.type(screen.getByLabelText(/whole fingerprint/), "ab".repeat(32));
    expect(pin).toHaveAttribute("aria-description", "Enter your password.");
  });

  it("says what the helper left out of an incomplete answer", async () => {
    const incomplete = {
      ...noHelper,
      key_state: "pinned",
      helper: { state: "ok", ops: [], reason: null },
      attestation: {
        ...noHelper.attestation,
        reason: "report_incomplete",
        helper_reason: "table_unreadable",
      },
    };
    mockApi(
      hub({
        "GET /api/v1/hosts/{name}/helper": { body: incomplete },
        "GET /api/v1/knowledge/hosts/{name}/management-paths": {
          body: { host: "nas", coverage_available: false, paths: [] },
        },
        "GET /api/v1/hosts/{name}/containment": { body: { available: false, blocks: [] } },
        "GET /api/v1/hosts/{name}/firewall-selftest": {
          body: { state: "unknown", expected_minutes: 2 },
        },
      }),
    );
    renderAt("/hosts/nas?tab=safety", hostRoutes);
    expect(
      await screen.findByText(
        "Its answer left something out. The helper says it could not read a routing table.",
      ),
    ).toBeInTheDocument();
  });

  it("says why the agent log cannot be read", async () => {
    mockApi(
      hub({
        "GET /api/v1/hosts/{name}/logs": {
          status: 409,
          body: { error: "conflict", message: "the agent is too old to send logs; update it" },
        },
      }),
    );
    renderAt("/hosts/nas?tab=log", hostRoutes);
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "The agent is too old to send logs; update it.",
    );
  });
});
