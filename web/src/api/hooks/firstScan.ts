import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api } from "../client";
import { keys } from "../queryClient";
import { call } from "../types";
import type { components } from "../schema";

type Schemas = components["schemas"];

/** What a host's first scan found: findings by kind and the known conditions accepted. */
export type FirstScanReview = Schemas["FirstScanReviewDto"];
/** One finding of the first scan. */
export type FirstScanFinding = Schemas["FirstScanFindingDto"];
/** A known condition the hub made from what the host had when it started. */
export type FirstScanKnown = Schemas["FirstScanKnownDto"];
/** A person's decision about one finding. */
export type FirstScanDecision = Schemas["FirstScanDecisionRequest"];

/** The review of host `name`'s first scan. */
export function useFirstScan(name: string) {
  return useQuery({
    queryKey: keys.firstScan(name),
    queryFn: () =>
      call<FirstScanReview>(
        api.GET("/api/v1/hosts/{name}/first-scan", { params: { path: { name } } }),
      ),
  });
}

/** What changes with a decision: the review, the host's count and the incident lists. */
function useRefresh(host: string) {
  const client = useQueryClient();
  return () =>
    Promise.all([
      client.invalidateQueries({ queryKey: keys.firstScan(host) }),
      client.invalidateQueries({ queryKey: keys.host(host) }),
      client.invalidateQueries({ queryKey: keys.hosts }),
      client.invalidateQueries({ queryKey: keys.ackRules }),
      client.invalidateQueries({ queryKey: ["incidents"] }),
    ]);
}

/** Decides one finding: a real problem, or expected (a known condition with a note). */
export function useDecideFinding(host: string) {
  const onSuccess = useRefresh(host);
  return useMutation({
    mutationFn: ({ id, body }: { id: string; body: FirstScanDecision }) =>
      call(
        api.POST("/api/v1/incidents/{id}/first-scan-decision", {
          params: { path: { id } },
          body,
        }),
      ),
    onSuccess,
  });
}

/** Marks every listener and container the hub accepted on this host as reviewed. */
export function useAcceptKnown(host: string) {
  const onSuccess = useRefresh(host);
  return useMutation({
    mutationFn: () =>
      call<Schemas["AcceptKnownResponse"]>(
        api.POST("/api/v1/hosts/{name}/first-scan/accept-known", {
          params: { path: { name: host } },
          body: {},
        }),
      ),
    onSuccess,
  });
}
