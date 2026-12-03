/**
 * What an answer's `[incident:ID]`, `[operation:ID]` and `[host:ID]` tags point at. The hub
 * keeps only tags of things the Operator was shown, so each is real when the answer settles;
 * it is still loaded live, so its name and status are current and a removed one says so.
 */
import { useQuery } from "@tanstack/react-query";
import { ApiError, api, unwrap } from "../../api/client";
import { keys } from "../../api/events";
import type { IconName } from "../../ui/icons";
import type { RefKind } from "../../ui/markdownInline";
import { stateLook } from "../incidents/tone";
import { kindWord } from "../operations/OperationTable";
import { operationLook } from "../operations/tone";

/** One reference in an answer. */
export type Ref = { kind: RefKind; id: string };

const TAG = /\[(incident|operation|host):([A-Za-z0-9-]{1,64})\]/g;

/** Every reference in `text`, in order and once each. */
export function refsIn(text: string): Ref[] {
  const seen = new Set<string>();
  const out: Ref[] = [];
  for (const m of text.matchAll(TAG)) {
    const key = `${m[1]}:${m[2]}`;
    if (!seen.has(key)) {
      seen.add(key);
      out.push({ kind: m[1] as RefKind, id: m[2]! });
    }
  }
  return out;
}

/** `text` without its tags, for an answer still being written: none is checked yet. */
export function withoutRefs(text: string): string {
  return text
    .replace(/[ \t]?\[(incident|operation|host):[A-Za-z0-9-]{0,64}\]?$/, "")
    .replace(/[ \t]?\[(incident|operation|host):[A-Za-z0-9-]{1,64}\]/g, "");
}

/** What a reference shows: a name, a status, a line of context and where it opens. */
export type RefInfo =
  | { state: "loading"; icon: IconName; word: string }
  | { state: "gone"; icon: IconName; word: string }
  | {
      state: "found";
      icon: IconName;
      word: string;
      name: string;
      status: { label: string; tone: ReturnType<typeof stateLook>["tone"]; icon: IconName };
      context: string;
      to: string;
    };

const ICONS: Record<RefKind, IconName> = {
  incident: "incidents",
  operation: "operations",
  host: "hosts",
};

const missing = (error: unknown) => error instanceof ApiError && error.status === 404;

/** Loads what `ref` points at, sharing the cache the incident, operation and host pages use. */
export function useRefInfo({ kind, id }: Ref): RefInfo {
  const icon = ICONS[kind];
  const incident = useQuery({
    queryKey: [...keys.incidents, "detail", id],
    enabled: kind === "incident",
    retry: (n, error) => !missing(error) && n < 2,
    queryFn: () => unwrap(api.GET("/api/v1/incidents/{id}", { params: { path: { id } } })),
  });
  const operation = useQuery({
    queryKey: [...keys.operations, "detail", id],
    enabled: kind === "operation",
    retry: (n, error) => !missing(error) && n < 2,
    queryFn: () => unwrap(api.GET("/api/v1/operations/{id}", { params: { path: { id } } })),
  });
  const hosts = useQuery({
    queryKey: [...keys.hosts, "list"],
    enabled: kind === "host",
    queryFn: () => unwrap(api.GET("/api/v1/hosts")),
  });
  if (kind === "incident") {
    if (incident.isError) return { state: "gone", icon, word: "incident" };
    if (!incident.data) return { state: "loading", icon, word: "incident" };
    const { incident: found, host } = incident.data;
    return {
      state: "found",
      icon,
      word: "Incident",
      name: found.title,
      status: stateLook(found),
      context: host,
      to: `/incidents/${id}`,
    };
  }
  if (kind === "operation") {
    if (operation.isError) return { state: "gone", icon, word: "operation" };
    if (!operation.data) return { state: "loading", icon, word: "operation" };
    const found = operation.data.operation;
    return {
      state: "found",
      icon,
      word: "Operation",
      name: found.goal,
      status: operationLook(found.status),
      context: kindWord(found.kind),
      to: `/operations/${id}`,
    };
  }
  if (!hosts.data) return { state: hosts.isError ? "gone" : "loading", icon, word: "host" };
  const host = hosts.data.find((h) => h.id === id);
  if (!host) return { state: "gone", icon, word: "host" };
  const open = host.open_incidents;
  return {
    state: "found",
    icon,
    word: "Host",
    name: host.name,
    status: host.connected
      ? { label: "Connected", tone: "sage", icon: "ok" }
      : { label: "Offline", tone: "soft", icon: "leave" },
    context: open === 0 ? "No open incidents" : `${open} open incident${open === 1 ? "" : "s"}`,
    to: `/hosts/${encodeURIComponent(host.name)}`,
  };
}
