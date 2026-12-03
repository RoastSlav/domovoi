/** The queries behind "what needs you", shared by Home and Attention. */
import { useQueries, useQuery } from "@tanstack/react-query";
import { api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";

type Operation = Schemas["OperationSummaryDto"];

/** Every status of an operation that has not finished. */
const OPEN_STATUSES = [
  "waiting_approval",
  "waiting_user",
  "paused",
  "running",
  "waiting_agent",
  "waiting_timer",
  "queued",
] as const;

/** Operations that have not finished, one request per status so none is cut off by paging. */
export function useOpenOperations() {
  return useQuery({
    queryKey: [...keys.operations, "open"],
    queryFn: async () => {
      const pages = await Promise.all(
        OPEN_STATUSES.map((status) =>
          unwrap(api.GET("/api/v1/operations", { params: { query: { status, limit: 100 } } })),
        ),
      );
      return pages.flatMap((page) => page.items);
    },
  });
}

/** Every host with its agent's presence. */
export function useHosts() {
  return useQuery({
    queryKey: [...keys.hosts, "list"],
    queryFn: () => unwrap(api.GET("/api/v1/hosts")),
  });
}

/** Open incidents triage did not judge expected or only worth watching. */
export function useActionIncidents() {
  return useQuery({
    queryKey: [...keys.incidents, "needs_action"],
    queryFn: () =>
      unwrap(
        api.GET("/api/v1/incidents", { params: { query: { group: "needs_action", limit: 200 } } }),
      ),
  });
}

/** Open advisories. */
export function useAdvisories() {
  return useQuery({
    queryKey: [...keys.advisories],
    queryFn: () => unwrap(api.GET("/api/v1/advisories")),
  });
}

/** At most this many operation details are loaded for approval deadlines and step lines. */
const DETAIL_LIMIT = 10;

/** Operation details (executions and trace) for the given operations, at most ten. */
export function useOperationDetails(ids: readonly string[]) {
  const wanted = ids.slice(0, DETAIL_LIMIT);
  return useQueries({
    queries: wanted.map((id) => ({
      queryKey: [...keys.operations, "detail", id],
      queryFn: () => unwrap(api.GET("/api/v1/operations/{id}", { params: { path: { id } } })),
    })),
    combine: (results) => {
      const byId = new Map<string, Schemas["OperationDetailDto"]>();
      results.forEach((result, i) => {
        const id = wanted[i];
        if (id && result.data) {
          byId.set(id, result.data);
        }
      });
      return byId;
    },
  });
}

/** When the earliest open approval of an operation closes. */
export function approvalDeadline(detail: Schemas["OperationDetailDto"] | undefined): string | null {
  const open = (detail?.executions ?? [])
    .filter((execution) => execution.state === "awaiting_approval")
    .map((execution) => execution.expires_at)
    .sort();
  return open[0] ?? null;
}

/** Looks a host up by id or name and gives its name. */
export function hostNamer(hosts: readonly Schemas["HostDto"][] | undefined) {
  const names = new Map<string, string>();
  for (const host of hosts ?? []) {
    names.set(host.id, host.name);
    names.set(host.name, host.name);
  }
  return (idOrName: string | null | undefined): string | null =>
    idOrName ? (names.get(idOrName) ?? idOrName) : null;
}

/** The first host an operation acts on, by name. */
export function operationHost(operation: Operation, name: ReturnType<typeof hostNamer>) {
  return name(operation.hosts[0]);
}

/** Operations waiting on the owner: an approval, an answer, or an unknown outcome. */
export function waitsOnOwner(operation: Operation): boolean {
  return (
    operation.status === "waiting_approval" ||
    operation.status === "waiting_user" ||
    operation.status === "paused"
  );
}
