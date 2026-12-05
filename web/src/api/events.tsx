/**
 * The live connection: one event stream for incidents, approvals and operations. A journal row
 * on a topic refetches that topic's queries; a reset refetches everything. Areas with no topic
 * (hosts, settings, audit) poll instead; see `queryClient`.
 */
import { QueryClient, useQueryClient } from "@tanstack/react-query";
import { createContext, useContext, useEffect, useState, type ReactNode } from "react";

/** Query keys are grouped by the event topic that changes them. */
export const keys = {
  overview: ["overview"] as const,
  incidents: ["incidents"] as const,
  operations: ["operations"] as const,
  hosts: ["hosts"] as const,
  packages: ["packages"] as const,
  knowledge: ["knowledge"] as const,
  notes: ["notes"] as const,
  conversations: ["conversations"] as const,
  advisories: ["advisories"] as const,
  audit: ["audit"] as const,
  policy: ["policy"] as const,
};

/**
 * An operation finishing changes the incident it works on (its report, header, facts, timeline
 * and work list), so an operation row also refreshes the open incident pages. Only the detail
 * queries: the lists change when the incident itself does.
 */
const INCIDENT_DETAIL = [...keys.incidents, "detail"] as const;

const TOPIC_KEYS: Record<string, ReadonlyArray<readonly string[]>> = {
  incidents: [keys.incidents, keys.overview],
  approvals: [keys.operations, keys.overview, INCIDENT_DETAIL],
  operations: [keys.operations, keys.overview, INCIDENT_DETAIL],
};

/** Refetches the queries a journal row on `topic` (for example `operation:<id>`) changes. */
export function invalidateTopic(client: QueryClient, topic: string): void {
  for (const key of TOPIC_KEYS[topic.split(":")[0] ?? ""] ?? []) {
    void client.invalidateQueries({ queryKey: key });
  }
}

/** The shared query client: data is fresh for 10 s and areas without live topics poll every 30 s. */
export function createQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: {
        staleTime: 10_000,
        refetchInterval: 30_000,
        refetchOnWindowFocus: true,
        retry: 1,
      },
    },
  });
}

/** Whether the live stream is connected. */
export type LiveState = "connecting" | "live" | "reconnecting";

const LiveContext = createContext<LiveState>("connecting");

/** Opens the event stream for the signed-in app and keeps queries current. */
export function LiveProvider({ children }: { children: ReactNode }) {
  const client = useQueryClient();
  const [state, setState] = useState<LiveState>("connecting");

  useEffect(() => {
    const source = new EventSource("/api/v1/events?topics=incidents,approvals,operations", {
      withCredentials: true,
    });
    source.addEventListener("ready", () => setState("live"));
    source.addEventListener("journal", (event) => {
      const row = JSON.parse((event as MessageEvent<string>).data) as { topics?: string[] };
      for (const topic of row.topics ?? []) {
        invalidateTopic(client, topic);
      }
    });
    source.addEventListener("reset", () => void client.invalidateQueries());
    source.onerror = () => setState("reconnecting");
    return () => source.close();
  }, [client]);

  return <LiveContext.Provider value={state}>{children}</LiveContext.Provider>;
}

/** The live connection's state, for the top bar indicator. */
export function useLiveState(): LiveState {
  return useContext(LiveContext);
}
