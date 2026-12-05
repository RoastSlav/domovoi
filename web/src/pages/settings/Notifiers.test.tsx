import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "../../api/client";
import { mockApi, renderAt } from "../incidents/testing";
import { SettingsPage } from "./SettingsPage";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const routes = [{ path: "/settings/:group?", element: <SettingsPage /> }];

const saved = {
  ntfy: {
    url: "[set]",
    auth: "bearer",
    secret: "[set]",
    enabled: true,
    min_severity: "warning",
    timeout: "15s",
  },
  bare: { url: "[set]", auth: "none", enabled: true, min_severity: null, timeout: "15s" },
  loose: { auth: "bearer", enabled: true, min_severity: null, timeout: "15s" },
  room: {
    kind: "matrix",
    homeserver: "https://matrix.example.org",
    access_token: "[set]",
    room_id: "!abc123:matrix.example.org",
    enabled: true,
    min_severity: null,
    timeout: "15s",
  },
};

function settings() {
  return {
    hub: { name: "domovoi", timezone: "UTC", bind: "127.0.0.1:7420", public_url: null },
    llm_primary: null,
    llm_secondary: null,
    discord: null,
    webhooks: [],
    heartbeat: { configured: false, url: "[unset]", interval: null, failing: false },
    usage: { tokens_in: 0, tokens_out: 0, cost_usd: 0 },
    retention: { entries: [], backups_keep: 7, backups_keep_pre_migrate: 3 },
    editable: {
      revision: 3,
      values: { hub: { data_dir: "/var/lib/domovoi" }, notifiers: saved },
      fields: {},
      issues: [],
      last_apply: null,
    },
  };
}

function serve(test?: () => unknown) {
  return mockApi((path) => {
    if (path === "GET /api/v1/settings") return { body: settings() };
    if (path === "GET /api/v1/settings/schema") return { body: { properties: {} } };
    if (path === "GET /api/v1/advisories") return { body: [] };
    if (path === "GET /readyz") return { body: { ready: true, failing: [] } };
    if (path === "GET /api/v1/audit") return { body: { items: [], next_cursor: null } };
    if (path.startsWith("POST /api/v1/settings/test/notifier/")) return { body: test?.() };
    return { status: 404, body: { error: "not_found", message: path, issues: [] } };
  });
}

function patch() {
  return vi.spyOn(api, "PATCH").mockResolvedValue({
    data: { revision: 4, restarting: false },
    error: undefined,
    response: new Response(null, { status: 200 }),
  } as never);
}

const row = (name: string) =>
  screen.getByText(name, { selector: "code" }).closest("[role=listitem]");

describe("Notifiers", () => {
  it("lists notifiers with secrets shown as set or unset", async () => {
    serve();
    renderAt("/settings/notifications", routes);
    await screen.findByText("ntfy", { selector: "code" });
    const ntfy = within(row("ntfy") as HTMLElement);
    expect(ntfy.getByText(/Address saved · secret saved/)).toBeInTheDocument();
    expect(ntfy.getByText(/warnings and up/)).toBeInTheDocument();
    expect(within(row("bare") as HTMLElement).getByText("Address saved")).toBeInTheDocument();
    expect(
      within(row("loose") as HTMLElement).getByText(/Address not set · secret not set/),
    ).toBeInTheDocument();
    expect(document.body).not.toHaveTextContent("[set]");
  });

  it("adding a notifier asks for the password", async () => {
    serve();
    const sent = patch();
    const user = userEvent.setup();
    renderAt("/settings/notifications", routes);
    await user.click(await screen.findByRole("button", { name: "Add a notifier" }));
    await user.type(screen.getByLabelText("Name"), "home");
    await user.type(screen.getByLabelText("Address"), "https://ha.example.net/hook");
    await user.type(screen.getByLabelText("Token"), "s3cret-token");
    await user.click(screen.getByRole("button", { name: "Add it to the changes" }));
    expect(within(row("home") as HTMLElement).getByText("New")).toBeInTheDocument();

    const bar = screen.getByRole("region", { name: "Unsaved settings" });
    await user.click(within(bar).getByRole("button", { name: "Review and save…" }));
    expect(within(bar).getByText(/it changes where incidents are sent/)).toBeInTheDocument();
    expect(within(bar).getByRole("button", { name: "Save and restart" })).toBeDisabled();
    await user.type(within(bar).getByLabelText("Your password"), "secret-pass");
    await user.click(within(bar).getByRole("button", { name: "Save and restart" }));
    await waitFor(() => expect(sent).toHaveBeenCalledOnce());
    expect(sent.mock.calls[0]?.[1]).toMatchObject({
      body: {
        password: "secret-pass",
        changes: { notifiers: { home: { url: { set: "https://ha.example.net/hook" } } } },
      },
    });
  });

  it("test button shows result without response body", async () => {
    const calls = serve(() => ({
      ok: false,
      message: "The receiver answered 500",
      latency_ms: 87,
      body: "<secret-response>",
    }));
    const user = userEvent.setup();
    renderAt("/settings/notifications", routes);
    await screen.findByText("ntfy", { selector: "code" });
    await user.click(within(row("ntfy") as HTMLElement).getByRole("button", { name: "Test" }));
    expect(await screen.findByText("The receiver answered 500 · 87 ms")).toBeInTheDocument();
    expect(document.body).not.toHaveTextContent("secret-response");
    expect(calls.post).toHaveBeenCalledWith(
      "/api/v1/settings/test/notifier/{name}",
      expect.objectContaining({ body: { changes: {} } }),
    );
  });

  it("removing a notifier asks for confirmation and password", async () => {
    serve();
    const sent = patch();
    const user = userEvent.setup();
    renderAt("/settings/notifications", routes);
    await screen.findByText("ntfy", { selector: "code" });
    await user.click(within(row("ntfy") as HTMLElement).getByRole("button", { name: "Remove" }));
    expect(within(row("ntfy") as HTMLElement).getByText("Will be removed")).toBeInTheDocument();
    expect(sent).not.toHaveBeenCalled();

    const bar = screen.getByRole("region", { name: "Unsaved settings" });
    await user.click(within(bar).getByRole("button", { name: "Review and save…" }));
    expect(within(bar).getByText("Webhook ntfy")).toBeInTheDocument();
    expect(within(bar).getByText("removed")).toBeInTheDocument();
    expect(within(bar).getByRole("button", { name: "Save and restart" })).toBeDisabled();
    await user.type(within(bar).getByLabelText("Your password"), "secret-pass");
    await user.click(within(bar).getByRole("button", { name: "Save and restart" }));
    await waitFor(() => expect(sent).toHaveBeenCalledOnce());
    expect(sent.mock.calls[0]?.[1]).toMatchObject({
      body: { password: "secret-pass", changes: { notifiers: { ntfy: null } } },
    });
  });

  it("rows show the kind", async () => {
    serve();
    renderAt("/settings/notifications", routes);
    await screen.findByText("ntfy", { selector: "code" });
    const room = within(row("room") as HTMLElement);
    expect(room.getByText("Matrix")).toBeInTheDocument();
    expect(room.getByText("!abc123:matrix.example.org")).toBeInTheDocument();
    expect(room.getByText("Access token saved")).toBeInTheDocument();
    expect(room.queryByText(/no proof|bearer token|Address/)).not.toBeInTheDocument();
    const ntfy = within(row("ntfy") as HTMLElement);
    expect(ntfy.getByText("Webhook")).toBeInTheDocument();
    expect(ntfy.queryByText(/room /)).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Webhooks and Matrix" })).toBeInTheDocument();
  });

  it("adding a matrix notifier sends kind, homeserver and room id", async () => {
    serve();
    const sent = patch();
    const user = userEvent.setup();
    renderAt("/settings/notifications", routes);
    await user.click(await screen.findByRole("button", { name: "Add a notifier" }));
    await user.selectOptions(screen.getByLabelText("Kind"), "matrix");
    expect(screen.queryByLabelText("Address")).not.toBeInTheDocument();
    expect(screen.queryByLabelText("Proof")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Make one" })).not.toBeInTheDocument();
    await user.type(screen.getByLabelText("Name"), "family");
    await user.type(screen.getByLabelText("Homeserver"), "https://matrix.example.org");
    await user.type(screen.getByLabelText("Access token"), "syt_secret_token");
    await user.type(screen.getByLabelText("Room id"), "!xyz:matrix.example.org");
    await user.click(screen.getByRole("button", { name: "Add it to the changes" }));
    expect(within(row("family") as HTMLElement).getByText("New")).toBeInTheDocument();
    expect(document.body).not.toHaveTextContent("syt_secret_token");

    const bar = screen.getByRole("region", { name: "Unsaved settings" });
    await user.click(within(bar).getByRole("button", { name: "Review and save…" }));
    expect(within(bar).getByText("Matrix family")).toBeInTheDocument();
    await user.type(within(bar).getByLabelText("Your password"), "secret-pass");
    await user.click(within(bar).getByRole("button", { name: "Save and restart" }));
    await waitFor(() => expect(sent).toHaveBeenCalledOnce());
    expect(sent.mock.calls[0]?.[1]).toMatchObject({
      body: {
        password: "secret-pass",
        changes: {
          notifiers: {
            family: {
              kind: "matrix",
              homeserver: "https://matrix.example.org",
              access_token: { set: "syt_secret_token" },
              room_id: "!xyz:matrix.example.org",
            },
          },
        },
      },
    });
    const body = (
      sent.mock.calls[0]?.[1] as unknown as {
        body: { changes: { notifiers: { family: object } } };
      }
    ).body;
    const sentNotifier = body.changes.notifiers.family;
    expect(sentNotifier).not.toHaveProperty("url");
    expect(sentNotifier).not.toHaveProperty("auth");
  });

  it("a room alias is refused in the form", async () => {
    serve();
    const user = userEvent.setup();
    renderAt("/settings/notifications", routes);
    await user.click(await screen.findByRole("button", { name: "Add a notifier" }));
    await user.selectOptions(screen.getByLabelText("Kind"), "matrix");
    await user.type(screen.getByLabelText("Name"), "family");
    await user.type(screen.getByLabelText("Homeserver"), "https://matrix.example.org");
    await user.type(screen.getByLabelText("Access token"), "syt_secret_token");
    await user.type(screen.getByLabelText("Room id"), "#general:matrix.example.org");
    expect(screen.getByText(/aliases do not work. Use the room id/)).toBeInTheDocument();
    expect(screen.getByLabelText("Room id")).toBeInvalid();
    expect(screen.getByRole("button", { name: "Add it to the changes" })).toBeDisabled();
    await user.clear(screen.getByLabelText("Room id"));
    await user.type(screen.getByLabelText("Room id"), "!abc:matrix.example.org");
    expect(screen.getByRole("button", { name: "Add it to the changes" })).toBeEnabled();
  });
});
