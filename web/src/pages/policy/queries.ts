/**
 * Loads and changes the policy through the typed client: what the hub may do on its own, the
 * draft, published versions and recorded decisions. Policy has no live topic, so it is read on
 * focus and on the shared 30 s poll; every change refreshes everything under `keys.policy`.
 */
import {
  keepPreviousData,
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { api, ApiError, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";

export type Rule = Schemas["RuleDto"];

/** The policy at a glance: active version, draft header, recorder state, standing notes. */
export function usePolicy() {
  return useQuery({
    queryKey: [...keys.policy, "overview"],
    queryFn: () => unwrap(api.GET("/api/v1/policy")),
  });
}

/**
 * Whether the hub acts on its own right now. `null` when the hub runs no unattended execution
 * (it answers 503), which the page says rather than showing an error.
 */
export function useAutonomy() {
  return useQuery({
    queryKey: [...keys.policy, "autonomy"],
    refetchInterval: 15_000,
    queryFn: async () => {
      try {
        return await unwrap(api.GET("/api/v1/policy/autonomy"));
      } catch (error) {
        if (error instanceof ApiError && error.status === 503) return null;
        throw error;
      }
    },
  });
}

/** The draft, or `null` when there is none (the hub answers 404). */
export function useDraft() {
  return useQuery({
    queryKey: [...keys.policy, "draft"],
    queryFn: async () => {
      try {
        return await unwrap(api.GET("/api/v1/policy/draft"));
      } catch (error) {
        if (error instanceof ApiError && error.status === 404) return null;
        throw error;
      }
    },
  });
}

/** Published versions, newest first (the 100 latest; a homelab publishes far fewer). */
export function useVersions() {
  return useQuery({
    queryKey: [...keys.policy, "versions"],
    queryFn: async () =>
      (await unwrap(api.GET("/api/v1/policy/versions", { params: { query: { limit: 100 } } })))
        .items,
  });
}

/** One published version with its rules and what was acknowledged when it went out. */
export function useVersion(number: number | null) {
  return useQuery({
    queryKey: [...keys.policy, "version", number],
    enabled: number !== null && number > 0,
    staleTime: Infinity,
    queryFn: () =>
      unwrap(
        api.GET("/api/v1/policy/versions/{number}", {
          params: { path: { number: number ?? 0 } },
        }),
      ),
  });
}

/**
 * What a candidate rule set would do, measured against the active version or a draft revision.
 * Kept outside `keys.policy`, so a command (a wrong password) never re-runs the review under the
 * owner's feet; the publish flow re-runs it on purpose.
 */
export function usePreview(rules: Rule[] | null, baseRevision: number | null) {
  return useQuery({
    queryKey: ["policyPreview", baseRevision, rules],
    enabled: rules !== null,
    staleTime: Infinity,
    refetchInterval: false,
    placeholderData: keepPreviousData,
    queryFn: () =>
      unwrap(
        api.POST("/api/v1/policy/preview", {
          body: { rules: rules ?? [], base_revision: baseRevision },
        }),
      ),
  });
}

export type ShadowFilter = { host?: string; differing?: boolean; status?: string };

/** Recorded decisions, newest first, 50 a page, narrowed by host, status or a difference. */
export function useShadow(filter: ShadowFilter) {
  return useInfiniteQuery({
    queryKey: [...keys.policy, "shadow", filter],
    placeholderData: keepPreviousData,
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (last: Schemas["ShadowPageDto"]) => last.next_cursor ?? undefined,
    queryFn: ({ pageParam }) =>
      unwrap(
        api.GET("/api/v1/policy/shadow", {
          params: {
            query: {
              host: filter.host || undefined,
              status: filter.status || undefined,
              differing: filter.differing || undefined,
              cursor: pageParam,
              limit: 50,
            },
          },
        }),
      ),
  });
}

/** One recorded decision in full: what was asked, what each rule set decided, what was missing. */
export function useShadowDetail(executionId: string | null) {
  return useQuery({
    queryKey: [...keys.policy, "shadow", "detail", executionId],
    enabled: executionId !== null,
    staleTime: Infinity,
    queryFn: () =>
      unwrap(
        api.GET("/api/v1/policy/shadow/{execution_id}", {
          params: { path: { execution_id: executionId ?? "" } },
        }),
      ),
  });
}

/** The policy commands; each refreshes every policy query when it lands. */
export function usePolicyCommands() {
  const client = useQueryClient();
  const settle = () => client.invalidateQueries({ queryKey: keys.policy });
  return {
    pause: useMutation({
      mutationFn: (reason: string) =>
        unwrap(api.POST("/api/v1/policy/autonomy/pause", { body: { reason } })),
      onSettled: settle,
    }),
    resume: useMutation({
      mutationFn: (password: string) =>
        unwrap(api.POST("/api/v1/policy/autonomy/resume", { body: { password } })),
      onSettled: settle,
    }),
    reset: useMutation({
      mutationFn: ({ rule, password }: { rule: string; password: string }) =>
        unwrap(
          api.POST("/api/v1/policy/rules/{rule}/reset", {
            params: { path: { rule } },
            body: { password },
          }),
        ),
      onSettled: settle,
    }),
    save: useMutation({
      mutationFn: (body: Schemas["SaveDraftRequest"]) =>
        unwrap(api.PUT("/api/v1/policy/draft", { body })),
      onSettled: settle,
    }),
    discard: useMutation({
      mutationFn: (revision: number) =>
        unwrap(api.DELETE("/api/v1/policy/draft", { params: { query: { revision } } })),
      onSettled: settle,
    }),
    publish: useMutation({
      mutationFn: (body: Schemas["PublishRequest"]) =>
        unwrap(api.POST("/api/v1/policy/draft/publish", { body })),
      // Not awaited: publishing consumes the draft, and the flow must show its result before
      // the reloaded draft (now none) replaces the page.
      onSettled: () => void settle(),
    }),
    simulate: useMutation({
      mutationFn: (body: Schemas["SimulateRequest"]) =>
        unwrap(api.POST("/api/v1/policy/simulate", { body })),
    }),
  };
}
