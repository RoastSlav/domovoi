/** The search request, the merge of the hub's groups with the page's own, and recent picks. */
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useEffect, useMemo, useState } from "react";
import { api, unwrap } from "../../api/client";
import { LOCAL_ITEMS } from "./catalog";
import { KINDS, fromHub, hostBook, type Hit, type Kind } from "./hits";
import { fromLocal } from "./localHits";
import { parseQuery, scoreLocal } from "./rank";
import { useHostList } from "../hosts/queries";
import { useNow } from "../attention/useNow";

/** The value after it has stopped changing for `ms`. */
export function useSettled<T>(value: T, ms: number): T {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const timer = window.setTimeout(() => setSettled(value), ms);
    return () => window.clearTimeout(timer);
  }, [value, ms]);
  return settled;
}

/** One group of results, best first. */
export type Group = { kind: Kind; total: number; hits: Hit[] };

/** What a search asks for. */
export type SearchAsk = { text: string; limit: number; host?: string; kinds?: Kind[] };

const HUB_KINDS = new Set<Kind>([
  "host",
  "incident",
  "operation",
  "note",
  "fact",
  "chat",
  "package",
  "rule",
]);

/** A small lift for what the owner opened lately, so the place they go back to comes first. */
const RECENT_LIFT = 1.12;

/**
 * Searches the hub and the page's own catalogue and merges them into groups ordered by their
 * best hit. While a new search runs the last results stay (`stale` says so).
 */
export function useSearch({ text, limit, host, kinds }: SearchAsk) {
  const q = text.trim();
  const hubKinds = kinds?.filter((k) => HUB_KINDS.has(k));
  const askHub = q.length > 0 && (!kinds || (hubKinds?.length ?? 0) > 0);
  const hub = useQuery({
    queryKey: ["search", q, limit, host ?? "", hubKinds?.join(",") ?? ""],
    queryFn: () =>
      unwrap(
        api.GET("/api/v1/search", {
          params: { query: { q, limit, host: host || undefined, kinds: hubKinds?.join(",") } },
        }),
      ),
    enabled: askHub,
    placeholderData: keepPreviousData,
    staleTime: 10_000,
  });
  const hosts = useHostList();
  // "3 h ago" needs no finer clock than a minute.
  const now = useNow(60_000);
  const groups = useMemo(() => {
    if (!q) return [];
    const book = hostBook(hosts.data);
    const recent = new Set(readRecent().map((r) => r.key));
    const lift = (hit: Hit) =>
      recent.has(hit.key) ? { ...hit, score: hit.score * RECENT_LIFT } : hit;
    const out: Group[] = [];
    if (askHub && hub.data) {
      for (const g of hub.data.groups) {
        const hits = g.hits.map((h) => lift(fromHub(h, book, now)));
        const first = hits[0];
        if (first) out.push({ kind: first.kind, total: g.total, hits });
      }
    }
    if (!host) out.push(...localGroups(q, limit, kinds, lift));
    for (const g of out) g.hits.sort((a, b) => b.score - a.score);
    const top = (g: Group) => g.hits[0]?.score ?? 0;
    return out.sort((a, b) => top(b) - top(a) || KINDS.indexOf(a.kind) - KINDS.indexOf(b.kind));
  }, [q, limit, host, kinds, askHub, hub.data, hosts.data, now]);
  return {
    groups,
    /** The hub's answer is for an older text than the one shown. */
    stale: askHub && (hub.isPlaceholderData || hub.isFetching),
    /** Nothing has come back yet for any text. */
    waiting: askHub && hub.isPending,
    error: hub.error,
    retry: () => void hub.refetch(),
  };
}

function localGroups(
  q: string,
  limit: number,
  kinds: Kind[] | undefined,
  lift: (h: Hit) => Hit,
): Group[] {
  const query = parseQuery(q);
  const byKind = new Map<Kind, Hit[]>();
  for (const item of LOCAL_ITEMS) {
    if (kinds && !kinds.includes(item.kind)) continue;
    const scored = scoreLocal(query, { title: item.title, keys: item.keys, body: item.body });
    if (!scored) continue;
    const list = byKind.get(item.kind) ?? [];
    list.push(lift(fromLocal(item, scored)));
    byKind.set(item.kind, list);
  }
  return [...byKind].map(([kind, hits]) => {
    hits.sort((a, b) => b.score - a.score);
    return { kind, total: hits.length, hits: hits.slice(0, limit) };
  });
}

/** A result the owner opened, kept to offer again before anything is typed. */
export type Recent = Pick<Hit, "key" | "kind" | "title" | "meta" | "icon" | "tone" | "to">;

const RECENT_KEY = "domovoi.search.recent";
const RECENT_MAX = 6;

/** What the owner opened from the search lately, newest first. */
export function readRecent(): Recent[] {
  try {
    const parsed: unknown = JSON.parse(window.localStorage.getItem(RECENT_KEY) ?? "[]");
    return Array.isArray(parsed) ? (parsed as Recent[]).slice(0, RECENT_MAX) : [];
  } catch {
    return [];
  }
}

/** Remembers an opened result at the front of the recent list. */
export function rememberOpened(hit: Hit) {
  if (!hit.to) return;
  const entry: Recent = {
    key: hit.key,
    kind: hit.kind,
    title: hit.title,
    meta: hit.meta,
    icon: hit.icon,
    tone: hit.tone,
    to: hit.to,
  };
  const next = [entry, ...readRecent().filter((r) => r.key !== hit.key)].slice(0, RECENT_MAX);
  try {
    window.localStorage.setItem(RECENT_KEY, JSON.stringify(next));
  } catch {
    // A full or blocked store only loses the recent list.
  }
}
