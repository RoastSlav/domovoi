/**
 * Loads and changes operations through the typed client. Every key sits under
 * `keys.operations`, so the live stream refreshes them as the operation moves.
 */
import {
  keepPreviousData,
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { ApiError, api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";

/** The list tabs and the statuses each one asks the hub for (none: every status). */
export const TABS = [
  { id: "you", label: "Waiting on you", statuses: ["waiting_approval", "waiting_user", "paused"] },
  {
    id: "running",
    label: "Running",
    statuses: ["queued", "running", "waiting_agent", "waiting_timer"],
  },
  {
    id: "finished",
    label: "Finished",
    statuses: ["succeeded", "failed", "escalated", "cancelled"],
  },
  { id: "all", label: "All", statuses: [] },
] as const;

/** One list tab's id. */
export type TabId = (typeof TABS)[number]["id"];

type Summary = Schemas["OperationSummaryDto"];

/** One status's page of operations, a page at a time. */
async function fetchStatus(status: string | undefined, host: string, cursor: string | undefined) {
  return unwrap(
    api.GET("/api/v1/operations", {
      params: {
        query: {
          status,
          host: host || undefined,
          cursor,
          limit: 50,
        },
      },
    }),
  );
}

/**
 * The operations of one tab. The hub filters one status per request, so a tab with several
 * statuses asks for each and merges them newest first; only All pages further.
 */
export function useOperationList(tab: TabId, host: string) {
  const statuses = TABS.find((t) => t.id === tab)?.statuses ?? [];
  return useInfiniteQuery({
    queryKey: [...keys.operations, "list", tab, host],
    placeholderData: keepPreviousData,
    initialPageParam: undefined as string | undefined,
    queryFn: async ({ pageParam }) => {
      if (statuses.length === 0) {
        return fetchStatus(undefined, host, pageParam);
      }
      const pages = await Promise.all(statuses.map((s) => fetchStatus(s, host, undefined)));
      const seen = new Set<string>();
      const items: Summary[] = [];
      for (const item of pages.flatMap((p) => p.items)) {
        if (!seen.has(item.id)) {
          seen.add(item.id);
          items.push(item);
        }
      }
      items.sort((a, b) => b.updated_at.localeCompare(a.updated_at));
      return { items, next_cursor: null, as_of_seq: Math.max(...pages.map((p) => p.as_of_seq)) };
    },
    getNextPageParam: (page) => page.next_cursor ?? undefined,
  });
}

/** How often an open operation that is still working is read again, in milliseconds. */
export const POLL_MS = 3000;

/**
 * Statuses in which an operation is working on its own. It is polled then, since a long step
 * such as a model turn sends no event until it ends; ended ones and ones waiting on the owner
 * (approval, an answer, a pause) change only through the live stream.
 */
const WORKING = new Set(["queued", "running", "waiting_agent", "waiting_timer"]);

/** Whether an operation in `status` is still working on its own. */
export function isWorking(status: string | undefined): boolean {
  return status !== undefined && WORKING.has(status);
}

const detailKey = (id: string) => [...keys.operations, "detail", id];

/** One operation with its trace and executions, read again every few seconds while working. */
export function useOperation(id: string) {
  return useQuery({
    queryKey: detailKey(id),
    queryFn: () => unwrap(api.GET("/api/v1/operations/{id}", { params: { path: { id } } })),
    refetchInterval: (query) => (isWorking(query.state.data?.operation.status) ? POLL_MS : false),
  });
}

/**
 * One step in full: its intent, output and reason. Loaded only when the step is opened, and
 * read again with its operation while that is working.
 */
export function useStep(id: string, step: string | null) {
  const client = useQueryClient();
  return useQuery({
    queryKey: [...keys.operations, "step", id, step],
    enabled: step !== null,
    refetchInterval: () => {
      const detail = client.getQueryData<Schemas["OperationDetailDto"]>(detailKey(id));
      return isWorking(detail?.operation.status) ? POLL_MS : false;
    },
    queryFn: () =>
      unwrap(
        api.GET("/api/v1/operations/{id}/steps/{step}", {
          params: { path: { id, step: step ?? "" } },
        }),
      ),
  });
}

/** What the operation learned: problem, cause and fix, once it has a summary. */
export function useSummary(id: string, enabled: boolean) {
  return useQuery({
    queryKey: [...keys.operations, "summary", id],
    enabled,
    retry: false,
    queryFn: () => unwrap(api.GET("/api/v1/operations/{id}/summary", { params: { path: { id } } })),
  });
}

/** Earlier operations like this one. */
export function useSimilar(id: string) {
  return useQuery({
    queryKey: [...keys.operations, "similar", id],
    queryFn: () => unwrap(api.GET("/api/v1/operations/{id}/similar", { params: { path: { id } } })),
  });
}

/**
 * A host's name from its id or name: "Unknown host" for one the hub no longer knows, and an
 * ellipsis while the host list loads, so a raw id never reaches the screen.
 */
export function useHostName(): (idOrName: string) => string {
  const hosts = useQuery({
    queryKey: [...keys.hosts, "list"],
    queryFn: () => unwrap(api.GET("/api/v1/hosts")),
  });
  const names = new Map<string, string>();
  for (const host of hosts.data ?? []) {
    names.set(host.id, host.name);
    names.set(host.name, host.name);
  }
  return (idOrName) => names.get(idOrName) ?? (hosts.data ? "Unknown host" : "…");
}

/** Whether an error says operations are not enabled on this hub. */
export function notEnabled(error: unknown): boolean {
  return error instanceof ApiError && error.status === 503;
}

/** The commands an operation takes; each refreshes the operation queries when it lands. */
export function useOperationCommands(id: string) {
  const client = useQueryClient();
  const settle = () => client.invalidateQueries({ queryKey: keys.operations });
  const path = { params: { path: { id } } };
  const stepPath = (step: string) => ({ params: { path: { id, step } } });
  return {
    pause: useMutation({
      mutationFn: () => unwrap(api.POST("/api/v1/operations/{id}/pause", path)),
      onSuccess: settle,
    }),
    resume: useMutation({
      mutationFn: (extend: Schemas["ResumeOperationRequest"]["extend"]) =>
        unwrap(api.POST("/api/v1/operations/{id}/resume", { ...path, body: { extend } })),
      onSuccess: settle,
    }),
    cancel: useMutation({
      mutationFn: (reason: string | null) =>
        unwrap(api.POST("/api/v1/operations/{id}/cancel", { ...path, body: { reason } })),
      onSuccess: settle,
    }),
    answer: useMutation({
      mutationFn: ({
        step,
        text,
        choice,
      }: {
        step: string;
        text: string;
        choice?: Schemas["AnswerPick"];
      }) =>
        unwrap(
          api.POST("/api/v1/operations/{id}/steps/{step}/answer", {
            ...stepPath(step),
            body: { text, choice },
          }),
        ),
      // A pick can close the incident, so what shows it refreshes too.
      onSuccess: () =>
        Promise.all([
          settle(),
          client.invalidateQueries({ queryKey: keys.incidents }),
          client.invalidateQueries({ queryKey: keys.overview }),
        ]),
    }),
    approve: useMutation({
      mutationFn: ({ step, body }: { step: string; body: Schemas["ApproveStepRequest"] }) =>
        unwrap(
          api.POST("/api/v1/operations/{id}/steps/{step}/approve", { ...stepPath(step), body }),
        ),
      onSettled: settle,
    }),
    deny: useMutation({
      mutationFn: (step: string) =>
        unwrap(api.POST("/api/v1/operations/{id}/steps/{step}/deny", stepPath(step))),
      onSettled: settle,
    }),
    editSummary: useMutation({
      mutationFn: ({ field, body }: { field: string; body: Schemas["EditSummaryFieldRequest"] }) =>
        unwrap(
          api.POST("/api/v1/operations/{id}/summary/{field}", {
            params: { path: { id, field } },
            body,
          }),
        ),
      onSuccess: settle,
    }),
    resolveUnknown: useMutation({
      mutationFn: ({ step, body }: { step: string; body: Schemas["ResolveUnknownRequest"] }) =>
        unwrap(
          api.POST("/api/v1/operations/{id}/steps/{step}/resolve-unknown", {
            ...stepPath(step),
            body,
          }),
        ),
      onSuccess: settle,
    }),
  };
}
