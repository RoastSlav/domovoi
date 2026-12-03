/**
 * Reads the audit log through the typed client. The log has no live topic, so it is read on
 * focus and on the shared poll; a filter change keeps the rows on screen (dimmed) until the new
 * ones arrive, and "Show older" adds pages below them.
 */
import { keepPreviousData, useInfiniteQuery, useMutation, useQuery } from "@tanstack/react-query";
import { api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";

/** When an entry happened, as the When filter offers it. */
export type Span = "" | "today" | "7d" | "30d";

/** The filters, as the address holds them. `host` is a host name there; the hub is asked by id. */
export type AuditFilter = {
  q: string;
  who: "" | "person" | "chat" | "domovoi";
  group: string;
  host: string;
  span: Span;
};

export const NO_FILTER: AuditFilter = { q: "", who: "", group: "", host: "", span: "" };

const WHO = new Set(["person", "chat", "domovoi"]);
const SPANS = new Set(["today", "7d", "30d"]);

/** The filters in an address's query. */
export function filterFrom(params: URLSearchParams): AuditFilter {
  const who = params.get("who") ?? "";
  const span = params.get("when") ?? "";
  return {
    q: params.get("q") ?? "",
    who: WHO.has(who) ? (who as AuditFilter["who"]) : "",
    group: params.get("area") ?? "",
    host: params.get("host") ?? "",
    span: SPANS.has(span) ? (span as Span) : "",
  };
}

/** The address query for `filter`, leaving out what is unset. */
export function paramsFor(filter: AuditFilter): URLSearchParams {
  const out = new URLSearchParams();
  if (filter.q.trim()) out.set("q", filter.q);
  if (filter.who) out.set("who", filter.who);
  if (filter.group) out.set("area", filter.group);
  if (filter.host) out.set("host", filter.host);
  if (filter.span) out.set("when", filter.span);
  return out;
}

/** Whether any filter is set. */
export function filtered(filter: AuditFilter): boolean {
  return paramsFor(filter).toString() !== "";
}

/** The first instant `span` covers, as RFC 3339, measured from `now`. */
export function sinceOf(span: Span, now: number = Date.now()): string | undefined {
  if (!span) return undefined;
  if (span === "today") {
    const start = new Date(now);
    start.setHours(0, 0, 0, 0);
    return start.toISOString();
  }
  const days = span === "7d" ? 7 : 30;
  return new Date(now - days * 86_400_000).toISOString();
}

/** One page of entries per call, newest first; 50 a page. */
export function useAuditLog(filter: AuditFilter) {
  const q = filter.q.trim();
  return useInfiniteQuery({
    queryKey: [...keys.audit, "log", { ...filter, q }],
    placeholderData: keepPreviousData,
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (last: Schemas["AuditPageDto"]) => last.next_cursor ?? undefined,
    queryFn: ({ pageParam }) =>
      unwrap(
        api.GET("/api/v1/audit", {
          params: {
            query: {
              q: q || undefined,
              who: filter.who || undefined,
              group: filter.group || undefined,
              host: filter.host || undefined,
              since: sinceOf(filter.span),
              cursor: pageParam,
              limit: 50,
            },
          },
        }),
      ),
  });
}

/** The routine check of the newest entries, refreshed with the log. */
export function useRecentCheck() {
  return useQuery({
    queryKey: [...keys.audit, "verification", "recent"],
    queryFn: () =>
      unwrap(api.GET("/api/v1/audit/verification", { params: { query: { scope: "recent" } } })),
  });
}

/** A check of every entry back to the anchor, run on the owner's click. */
export function useFullCheck() {
  return useMutation({
    mutationFn: () =>
      unwrap(api.GET("/api/v1/audit/verification", { params: { query: { scope: "full" } } })),
  });
}
