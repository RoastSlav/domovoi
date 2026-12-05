/** Loads and changes incidents through the typed client; every key sits under `keys.incidents`. */
import {
  keepPreviousData,
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { ApiError, api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";

/** The list tabs and the API group each one asks for (none for All). */
export const TABS = [
  { id: "needs", label: "Needs action", group: "needs_action" },
  { id: "watching", label: "Watching", group: "monitor" },
  { id: "expected", label: "Expected", group: "expected" },
  { id: "resolved", label: "Resolved", group: "resolved" },
  { id: "all", label: "All", group: undefined },
] as const;

/** One list tab's id. */
export type TabId = (typeof TABS)[number]["id"];

/** The incident list for one tab and filter, a page at a time. */
export function useIncidentList(tab: TabId, q: string, host: string) {
  const group = TABS.find((t) => t.id === tab)?.group;
  return useInfiniteQuery({
    queryKey: [...keys.incidents, "list", tab, q, host],
    // A tab or filter change keeps the current rows on screen until the new ones arrive,
    // so the list never collapses to a loading line and back.
    placeholderData: keepPreviousData,
    initialPageParam: undefined as string | undefined,
    queryFn: ({ pageParam }) =>
      unwrap(
        api.GET("/api/v1/incidents", {
          params: {
            query: {
              group,
              q: q || undefined,
              host: host || undefined,
              cursor: pageParam,
              limit: 50,
            },
          },
        }),
      ),
    getNextPageParam: (page) => page.next_cursor ?? undefined,
  });
}

/** Every host, for names and the host filter. */
export function useHosts() {
  return useQuery({
    queryKey: [...keys.hosts, "list"],
    queryFn: () => unwrap(api.GET("/api/v1/hosts")),
  });
}

/** One incident with its card, report, timeline and work. */
export function useIncident(id: string) {
  return useQuery({
    queryKey: [...keys.incidents, "detail", id],
    queryFn: () => unwrap(api.GET("/api/v1/incidents/{id}", { params: { path: { id } } })),
  });
}

/** Past operations that fixed something like this incident. */
export function useSimilar(id: string) {
  return useQuery({
    queryKey: [...keys.incidents, "similar", id],
    queryFn: () =>
      unwrap(api.GET("/api/v1/incidents/{id}/similar-operations", { params: { path: { id } } })),
  });
}

/** The questions and answers the model still remembers for this incident. */
/**
 * Whether this hub runs without the model: the follow-ups read answers 503 then. Asking and
 * investigating both need the model, so both read this one answer.
 */
export function useNoModel(id: string): boolean {
  const { error } = useFollowups(id);
  return error instanceof ApiError && error.status === 503;
}

export function useFollowups(id: string) {
  return useQuery({
    queryKey: [...keys.incidents, "followups", id],
    queryFn: () =>
      unwrap(api.GET("/api/v1/incidents/{id}/followups", { params: { path: { id } } })),
    retry: false,
  });
}

/** The commands an incident takes; each refreshes the incident queries when it lands. */
export function useIncidentCommands(id: string) {
  const client = useQueryClient();
  const settle = () => client.invalidateQueries({ queryKey: keys.incidents });
  const path = { params: { path: { id } } };
  return {
    ack: useMutation({
      mutationFn: () => unwrap(api.POST("/api/v1/incidents/{id}/ack", path)),
      onSuccess: settle,
    }),
    mute: useMutation({
      mutationFn: (minutes: number) =>
        unwrap(api.POST("/api/v1/incidents/{id}/mute", { ...path, body: { minutes } })),
      onSuccess: settle,
    }),
    unmute: useMutation({
      mutationFn: () => unwrap(api.POST("/api/v1/incidents/{id}/unmute", path)),
      onSuccess: settle,
    }),
    confirmLink: useMutation({
      mutationFn: () => unwrap(api.POST("/api/v1/incidents/{id}/link/confirm", path)),
      onSuccess: settle,
    }),
    unlink: useMutation({
      mutationFn: (removeRelation: boolean) =>
        unwrap(
          api.POST("/api/v1/incidents/{id}/unlink", {
            ...path,
            body: { remove_relation: removeRelation },
          }),
        ),
      onSuccess: settle,
    }),
    dismiss: useMutation({
      mutationFn: (body: Schemas["DismissRequest"]) =>
        unwrap(api.POST("/api/v1/incidents/{id}/dismiss", { ...path, body })),
      onSuccess: settle,
    }),
    decide: useMutation({
      mutationFn: (body: Schemas["FirstScanDecisionRequest"]) =>
        unwrap(api.POST("/api/v1/incidents/{id}/first-scan-decision", { ...path, body })),
      onSuccess: settle,
    }),
    triage: useMutation({
      mutationFn: () =>
        unwrap(api.POST("/api/v1/incidents/{id}/triage", { params: { path: { id } } })),
      onSettled: settle,
    }),
    ask: useMutation({
      mutationFn: (question: string) =>
        unwrap(api.POST("/api/v1/incidents/{id}/ask", { ...path, body: { question } })),
      onSettled: settle,
    }),
    clear: useMutation({
      mutationFn: () => unwrap(api.POST("/api/v1/incidents/{id}/followups/clear", path)),
      onSuccess: settle,
    }),
  };
}
