import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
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
});
