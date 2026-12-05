import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "../../api/client";
import { ConnectionTest } from "./ConnectionTest";
import { SettingsContext, type SettingsState } from "./context";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function state(revision: number, model: string, applied: number): SettingsState {
  return {
    summary: { llm_primary: { kind: "openai_compatible" } } as unknown as SettingsState["summary"],
    editable: {
      revision,
      values: { llm: { primary: { kind: "openai_compatible", model } } },
      fields: {},
      issues: [],
      last_apply: { state: "applied", ok: true, at: "", revision: applied },
    } as unknown as SettingsState["editable"],
    schema: {},
    drafts: {},
    problems: {},
    set: vi.fn(),
    undo: vi.fn(),
  };
}

function view(client: QueryClient, s: SettingsState) {
  return (
    <QueryClientProvider client={client}>
      <SettingsContext.Provider value={s}>
        <ConnectionTest kind="llm" slot="primary" prefix="llm.primary" label="Ask the model" />
      </SettingsContext.Provider>
    </QueryClientProvider>
  );
}

describe("ConnectionTest", () => {
  it("asks a newly saved model once the hub runs it, and not on opening the page", async () => {
    const post = vi.spyOn(api, "POST").mockResolvedValue({
      data: { ok: true, message: "The model answered", latency_ms: 420 },
      error: undefined,
      response: new Response(null, { status: 200 }),
    } as never);
    const client = new QueryClient();
    const { rerender } = render(view(client, state(3, "old/model", 3)));
    expect(post).not.toHaveBeenCalled();

    // Saved, the hub still restarting: nothing yet.
    rerender(view(client, state(4, "new/model", 3)));
    expect(post).not.toHaveBeenCalled();

    // The hub runs the new settings: the model is asked once, with the saved values.
    rerender(view(client, state(4, "new/model", 4)));
    expect(await screen.findByText(/The model answered/)).toBeInTheDocument();
    expect(post).toHaveBeenCalledOnce();
    expect(post).toHaveBeenCalledWith("/api/v1/settings/test/llm", {
      body: { changes: {}, slot: "primary", password: undefined },
    });
    rerender(view(client, state(4, "new/model", 4)));
    await waitFor(() => expect(post).toHaveBeenCalledOnce());
  });

  it("tests the saved Discord webhook at once and asks the password for a new address", async () => {
    const post = vi.spyOn(api, "POST").mockResolvedValue({
      data: { ok: true, message: "Discord accepted the message", latency_ms: 120 },
      error: undefined,
      response: new Response(null, { status: 200 }),
    } as never);
    const client = new QueryClient();
    const hook = (s: SettingsState) => (
      <QueryClientProvider client={client}>
        <SettingsContext.Provider value={s}>
          <ConnectionTest kind="discord-webhook" prefix="discord.webhook_url" label="Send it" />
        </SettingsContext.Provider>
      </QueryClientProvider>
    );
    const user = userEvent.setup();
    const { rerender } = render(hook(state(3, "m", 3)));
    await user.click(screen.getByRole("button", { name: "Send it" }));
    expect(await screen.findByText(/Discord accepted the message/)).toBeInTheDocument();
    expect(post).toHaveBeenCalledWith("/api/v1/settings/test/discord-webhook", {
      body: { changes: {}, slot: undefined, password: undefined },
    });

    const changed = {
      ...state(3, "m", 3),
      drafts: { "discord.webhook_url": { set: "https://x" } },
    };
    rerender(hook(changed));
    await user.click(screen.getByRole("button", { name: "Send it" }));
    expect(screen.getByLabelText("Your password")).toBeInTheDocument();
    expect(post).toHaveBeenCalledOnce();
  });

  it("tests Telegram with the values as edited, through its own endpoint", async () => {
    const post = vi.spyOn(api, "POST").mockResolvedValue({
      data: { ok: true, message: "posted a test message in chat -100", latency_ms: 90 },
      error: undefined,
      response: new Response(null, { status: 200 }),
    } as never);
    const s = {
      ...state(1, "m", 1),
      drafts: { "telegram.chat_id": "-100", "discord.channel_id": "7" },
    } as SettingsState;
    render(
      <QueryClientProvider client={new QueryClient()}>
        <SettingsContext.Provider value={s}>
          <ConnectionTest kind="telegram" prefix="telegram" label="Send a test message" />
        </SettingsContext.Provider>
      </QueryClientProvider>,
    );
    await userEvent.click(screen.getByRole("button", { name: "Send a test message" }));
    expect(await screen.findByText(/posted a test message in chat -100/)).toBeInTheDocument();
    expect(post).toHaveBeenCalledOnce();
    expect(post).toHaveBeenCalledWith("/api/v1/settings/test/telegram", {
      body: { changes: { telegram: { chat_id: "-100" } }, slot: undefined, password: undefined },
    });
  });
});
