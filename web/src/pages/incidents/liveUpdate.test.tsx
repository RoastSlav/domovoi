import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, render, screen } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router";
import { afterEach, describe, expect, it, vi } from "vitest";
import { invalidateTopic } from "../../api/events";
import { IncidentPage } from "./IncidentPage";
import { detail, incident, mockApi } from "./testing";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("the incident page while an operation on it finishes", () => {
  it("swaps in the new report in place, keeping the old page until the new one arrives", async () => {
    const before = detail(incident(), {
      card: { badge: "Needs action", headline: "Old words", bullets: [], resolved: false },
    });
    const after = detail(incident(), {
      card: { badge: "Needs action", headline: "Fresh report", bullets: [], resolved: false },
    });
    let current = before;
    let release: (() => void) | undefined;
    let held = false;
    mockApi(async (path: string) => {
      if (path === "GET /api/v1/incidents/{id}") {
        if (held) await new Promise<void>((resolve) => (release = resolve));
        return { body: current };
      }
      if (path === "GET /api/v1/incidents/{id}/similar-operations")
        return { body: { as_of_seq: 1, label: "", items: [] } };
      if (path === "GET /api/v1/incidents/{id}/followups") return { body: { turns: [] } };
      return { status: 204 };
    });
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false, refetchInterval: false } },
    });
    render(
      <QueryClientProvider client={client}>
        <MemoryRouter initialEntries={["/incidents/inc-1"]}>
          <Routes>
            <Route path="/incidents/:id" element={<IncidentPage />} />
          </Routes>
        </MemoryRouter>
      </QueryClientProvider>,
    );
    expect(await screen.findByText("Old words")).toBeInTheDocument();

    // The investigation finishes: an operation row arrives on the stream.
    current = after;
    held = true;
    act(() => invalidateTopic(client, "operations"));
    await vi.waitFor(() => expect(release).toBeDefined());
    // While the new page loads, the old one stays: no loading line, no empty card.
    expect(screen.getByText("Old words")).toBeInTheDocument();
    expect(screen.queryByRole("status", { name: /Loading/ })).not.toBeInTheDocument();
    held = false;
    await act(async () => release?.());
    expect(await screen.findByText("Fresh report")).toBeInTheDocument();
    expect(screen.queryByText("Old words")).not.toBeInTheDocument();
  });

  it("leaves lists alone: an operation row refreshes incident pages, not incident lists", () => {
    const client = new QueryClient();
    const spy = vi.spyOn(client, "invalidateQueries");
    invalidateTopic(client, "operations");
    const keysTouched = spy.mock.calls.map((c) => JSON.stringify(c[0]?.queryKey));
    expect(keysTouched).toContain(JSON.stringify(["incidents", "detail"]));
    expect(keysTouched).not.toContain(JSON.stringify(["incidents"]));
  });
});
