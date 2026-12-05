import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "../../api/client";
import { mockApi, renderAt } from "../incidents/testing";
import { SettingsPage } from "./SettingsPage";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const routes = [{ path: "/settings/:group?", element: <SettingsPage /> }];

type LastApply = {
  state: string;
  ok?: boolean;
  at: string;
  revision?: number;
  undone_revision?: number;
  message?: string;
};

function settings(revision: number, last: LastApply | null = null) {
  return {
    hub: {
      name: "domovoi",
      timezone: "UTC",
      bind: "127.0.0.1:7420",
      public_url: null,
      trusted_proxies: [],
    },
    llm_primary: null,
    llm_secondary: null,
    triage: {
      enabled: false,
      concurrency: 2,
      per_hour_runs: 6,
      reserved_for_incidents: 2,
      monthly_budget_usd: null,
    },
    discord: null,
    telegram: null,
    webhooks: [],
    heartbeat: { configured: false, url: "[unset]", interval: null, failing: false },
    usage: { tokens_in: 0, tokens_out: 0, cost_usd: 0 },
    retention: { entries: [], backups_keep: 7, backups_keep_pre_migrate: 3 },
    editable: {
      revision,
      values: { hub: { data_dir: "/var/lib/domovoi" }, notify: { digest: { time: "09:00" } } },
      fields: { "hub.data_dir": "env:DOMOVOI_HUB__DATA_DIR", "hub.timezone": "file" },
      issues: [],
      last_apply: last,
    },
  };
}

const schema = {
  properties: {
    hub: { properties: { name: { default: "domovoi" }, timezone: { default: "UTC" } } },
    backup: { properties: { keep: { default: 7 } } },
    telegram: { properties: { enabled: { default: false } } },
  },
};

/** The Telegram bot card: the panel its heading names. */
function telegramCard(): HTMLElement {
  const card = document.querySelector<HTMLElement>('[aria-labelledby="settings-telegram"]');
  if (!card) throw new Error("the Telegram bot card is not on the page");
  return card;
}

function serve(state: { current: ReturnType<typeof settings> }) {
  return mockApi((path) => {
    if (path === "GET /api/v1/settings") return { body: state.current };
    if (path === "GET /api/v1/settings/schema") return { body: schema };
    if (path === "GET /api/v1/advisories") return { body: [] };
    if (path === "GET /readyz") return { body: { ready: true, failing: [] } };
    if (path === "GET /api/v1/audit") return { body: { items: [], next_cursor: null } };
    return { status: 404, body: { error: "not_found", message: path, issues: [] } };
  });
}

function patch(
  answer: (body: { base_revision: number; changes: unknown; password?: string }) => {
    status?: number;
    body: unknown;
  },
) {
  return vi.spyOn(api, "PATCH").mockImplementation((async (
    _path: string,
    init: { body: never },
  ) => {
    const { status = 200, body } = answer(init.body);
    const ok = status < 400;
    return {
      data: ok ? body : undefined,
      error: ok ? undefined : body,
      response: new Response(null, { status }),
    };
  }) as never);
}

describe("Settings page", () => {
  it("shows the hub's health, the groups, and locks a field set in hub.toml", async () => {
    serve({ current: settings(3) });
    renderAt("/settings/hub", routes);
    expect(await screen.findByText("Healthy")).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: "Settings groups" })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Notifications/ })).toBeInTheDocument();
    expect(screen.getByLabelText(/^Time zone/)).toBeDisabled();
    expect(screen.getByText("hub.toml")).toBeInTheDocument();
    const results = await axe.run(document.body);
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });

  it("saves a plain change without the password and follows the restart to applied", async () => {
    const state = { current: settings(3) };
    serve(state);
    const sent = patch((body) => {
      expect(body).toEqual({ base_revision: 3, changes: { hub: { name: "attic" } } });
      return { body: { revision: 4, restarting: true } };
    });
    const user = userEvent.setup();
    renderAt("/settings/hub", routes);
    await user.type(await screen.findByLabelText("Name"), "attic");
    const bar = screen.getByRole("region", { name: "Unsaved settings" });
    expect(bar).toHaveTextContent("1 unsaved change in Hub");
    await user.click(within(bar).getByRole("button", { name: "Review and save…" }));
    expect(within(bar).getByText("attic")).toBeInTheDocument();
    expect(within(bar).queryByLabelText("Your password")).not.toBeInTheDocument();
    await user.click(within(bar).getByRole("button", { name: "Save and restart" }));
    expect(sent).toHaveBeenCalledOnce();
    expect(await within(bar).findByText(/restarting with it/)).toBeInTheDocument();
    state.current = settings(4, {
      state: "applied",
      ok: true,
      at: new Date().toISOString(),
      revision: 4,
    });
    expect(
      await within(bar).findByText(/Applied. The hub is running revision 4/, {}, { timeout: 3000 }),
    ).toBeInTheDocument();
  });

  it("asks the password for a change that needs it, and says why", async () => {
    serve({ current: settings(3) });
    const sent = patch(() => ({ body: { revision: 4, restarting: false } }));
    const user = userEvent.setup();
    renderAt("/settings/data", routes);
    await user.type(await screen.findByLabelText("Backups kept"), "3");
    const bar = screen.getByRole("region", { name: "Unsaved settings" });
    await user.click(within(bar).getByRole("button", { name: "Review and save…" }));
    expect(within(bar).getByText(/recovery points/)).toBeInTheDocument();
    expect(within(bar).getByRole("button", { name: "Save and restart" })).toBeDisabled();
    await user.type(within(bar).getByLabelText("Your password"), "secret-pass");
    await user.click(within(bar).getByRole("button", { name: "Save and restart" }));
    await waitFor(() => expect(sent).toHaveBeenCalledOnce());
    expect(sent.mock.calls[0]?.[1]).toMatchObject({ body: { password: "secret-pass" } });
    expect(
      await within(bar).findByText(/applies the next time the hub starts/),
    ).toBeInTheDocument();
  });

  it("keeps the changes and says why when the hub rolls them back", async () => {
    serve({ current: settings(3) });
    patch(() => ({
      status: 400,
      body: { error: "apply_failed", message: "the chat token was refused", issues: [] },
    }));
    const user = userEvent.setup();
    renderAt("/settings/hub", routes);
    await user.type(await screen.findByLabelText("Name"), "attic");
    const bar = screen.getByRole("region", { name: "Unsaved settings" });
    await user.click(within(bar).getByRole("button", { name: "Review and save…" }));
    await user.click(within(bar).getByRole("button", { name: "Save and restart" }));
    expect(
      await within(bar).findByText(/Not applied. the chat token was refused/),
    ).toBeInTheDocument();
    expect(screen.getByLabelText("Name")).toHaveValue("attic");
  });

  it("marks the fields the hub found problems with", async () => {
    serve({ current: settings(3) });
    patch(() => ({
      status: 400,
      body: {
        error: "invalid",
        message: "the settings are not valid",
        issues: [{ path: "hub.name", message: "must not be empty", severity: "error" }],
      },
    }));
    const user = userEvent.setup();
    renderAt("/settings/hub", routes);
    await user.type(await screen.findByLabelText("Name"), "x");
    const bar = screen.getByRole("region", { name: "Unsaved settings" });
    await user.click(within(bar).getByRole("button", { name: "Review and save…" }));
    await user.click(within(bar).getByRole("button", { name: "Save and restart" }));
    expect(await screen.findByText("must not be empty")).toBeInTheDocument();
    expect(within(bar).getByText(/One problem is marked/)).toBeInTheDocument();
  });

  it("folds a switched-off section, names what it needs when on, and counts on-then-off as no change", async () => {
    serve({ current: settings(3) });
    const user = userEvent.setup();
    renderAt("/settings/notifications", routes);
    const bot = await screen.findByRole("switch", { name: /Run the bot/ });
    expect(bot).not.toBeChecked();
    expect(screen.getByText(/Nothing is posted to Discord/)).toBeInTheDocument();
    await user.click(bot);
    expect(bot).toBeChecked();
    expect(
      screen.getByText("Set Bot token, Channel ID and Who may press buttons before it can run."),
    ).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Unsaved settings" })).toHaveTextContent(
      "1 unsaved change in Notifications",
    );
    await user.click(bot);
    expect(screen.getByText(/Nothing is posted to Discord/)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Notifications/ })).not.toHaveTextContent(/unsaved/);
  });

  it("shows the Telegram bot card after the Discord cards, built like the Discord one", async () => {
    serve({ current: settings(3) });
    const user = userEvent.setup();
    renderAt("/settings/notifications", routes);
    const heading = await screen.findByRole("heading", { name: "Telegram bot" });
    const webhook = screen.getByRole("heading", { name: "Discord webhook" });
    expect(
      webhook.compareDocumentPosition(heading) & Node.DOCUMENT_POSITION_FOLLOWING,
      "after the Discord cards",
    ).toBeTruthy();
    expect(screen.getByText(/Nothing is posted to Telegram/)).toBeInTheDocument();

    const bot = screen.getByRole("switch", { name: /Run the Telegram bot/ });
    expect(bot).not.toBeChecked();
    await user.click(bot);
    expect(bot).toBeChecked();
    expect(
      screen.getByText(
        "Set Telegram bot token, Chat ID and Who may press buttons before it can run.",
      ),
    ).toBeInTheDocument();
    const card = telegramCard();
    expect(within(card).getByRole("button", { name: "Send a test message" })).toBeInTheDocument();
    expect(screen.getByText(/Create the bot with @BotFather/)).toBeInTheDocument();
    expect(screen.getByText(/message @getidsbot/)).toBeInTheDocument();
    expect(screen.getByText(/@userinfobot shows yours/)).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Unsaved settings" })).toHaveTextContent(
      "1 unsaved change in Notifications",
    );
    await user.click(bot);
    expect(screen.getByText(/Nothing is posted to Telegram/)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Notifications/ })).not.toHaveTextContent(/unsaved/);
  });

  it("asks for the password when the Telegram user list changes, as for Discord", async () => {
    serve({ current: settings(3) });
    const user = userEvent.setup();
    renderAt("/settings/notifications", routes);
    await screen.findByRole("heading", { name: "Telegram bot" });
    await user.click(screen.getByRole("switch", { name: /Run the Telegram bot/ }));
    const card = telegramCard();
    const ids = within(card).getByLabelText(/Who may press buttons/);
    await user.type(ids, "42{Enter}");
    const bar = screen.getByRole("region", { name: "Unsaved settings" });
    await user.click(within(bar).getByRole("button", { name: "Review and save…" }));
    expect(within(bar).getByLabelText("Your password")).toBeInTheDocument();
    expect(within(bar).getByText(/widens who can approve actions from chat/)).toBeInTheDocument();
  });
});
