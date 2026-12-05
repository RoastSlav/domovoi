/** Turns hub data into the list of things that wait for the owner, most urgent first. */
import type { Schemas } from "../../api/client";
import { approvalDeadline, hostNamer, operationHost } from "./data";
import { ms } from "./format";
import { ATTENTION_ORDER, pauseWords, verdictLook, type AttentionKind } from "./tone";
import { advisoryLink } from "./advisoryLink";

/** One thing that waits for the owner. */
export type AttentionItem = {
  key: string;
  kind: AttentionKind;
  /** The host's name, when it is about one. */
  host: string | null;
  title: string;
  /** Why it needs the owner, one short line. */
  why: string;
  /** Since when, RFC 3339. */
  since: string | null;
  /** When it stops waiting, RFC 3339 (approvals and questions). */
  expiresAt: string | null;
  /** Where its one button goes. */
  to: string;
  /** The incident's severity (`critical`, `warning`, `info`), for incident rows. */
  severity?: string;
};

/** Everything the list is built from. */
export type AttentionSources = {
  operations: readonly Schemas["OperationSummaryDto"][];
  hosts: readonly Schemas["HostDto"][];
  incidents: readonly Schemas["IncidentSummary"][];
  advisories: readonly Schemas["AdvisoryDto"][];
  details: ReadonlyMap<string, Schemas["OperationDetailDto"]>;
};

function fromOperation(
  operation: Schemas["OperationSummaryDto"],
  sources: AttentionSources,
  name: ReturnType<typeof hostNamer>,
): AttentionItem | null {
  const base = {
    key: `op:${operation.id}`,
    host: operationHost(operation, name),
    title: operation.goal,
    since: operation.updated_at,
    to: `/operations/${operation.id}`,
  };
  switch (operation.status) {
    case "waiting_approval":
      return {
        ...base,
        kind: "approval",
        why: "A plan waits for your approval",
        expiresAt: approvalDeadline(sources.details.get(operation.id)),
      };
    case "waiting_user":
      return {
        ...base,
        kind: "question",
        why: operation.question?.text ?? "The operation asked you something",
        expiresAt: operation.question?.expires_at ?? null,
      };
    case "paused": {
      const unknown = operation.pause_reason?.type === "outcome_unknown";
      return {
        ...base,
        kind: unknown ? "unknown" : "paused",
        why: pauseWords(operation.pause_reason),
        expiresAt: null,
      };
    }
    default:
      return null;
  }
}

/** Builds the list: grouped by urgency, newest first inside each group. */
export function buildAttention(sources: AttentionSources): AttentionItem[] {
  const name = hostNamer(sources.hosts);
  const items: AttentionItem[] = [];

  for (const operation of sources.operations) {
    const item = fromOperation(operation, sources, name);
    if (item) items.push(item);
  }
  // An incident that follows its cause is listed under the cause, not on its own.
  const followers = new Map<string, string[]>();
  for (const incident of sources.incidents) {
    if (!incident.follows || incident.status === "resolved") continue;
    followers.set(incident.follows, [...(followers.get(incident.follows) ?? []), incident.title]);
  }
  for (const incident of sources.incidents) {
    if (incident.status === "resolved" || incident.status === "pending") continue;
    if (incident.follows) continue;
    const also = followers.get(incident.id);
    items.push({
      key: `inc:${incident.id}`,
      kind: incident.severity === "critical" ? "critical" : "warning",
      host: name(incident.host_id),
      title: incident.title,
      why: `Verdict: ${verdictLook(incident).label}${also ? ` · Also affecting: ${also.join(", ")}` : ""}`,
      since: incident.opened_at,
      expiresAt: null,
      to: `/incidents/${incident.id}`,
      severity: incident.severity,
    });
  }
  for (const host of sources.hosts) {
    if (!host.agent_enrolled || host.connected) continue;
    items.push({
      key: `host:${host.id}`,
      kind: "offline",
      host: host.name,
      title: "Agent is not reporting",
      why: "Checks on this host have stopped",
      since: host.last_seen ?? null,
      expiresAt: null,
      to: `/hosts/${encodeURIComponent(host.name)}`,
    });
  }
  for (const advisory of sources.advisories) {
    const host = name(advisory.host_id);
    items.push({
      key: `adv:${advisory.id}`,
      kind: "advisory",
      host,
      title: advisory.title,
      why: advisory.detail,
      since: advisory.created_at,
      expiresAt: null,
      to: advisoryLink(advisory, host),
    });
  }

  const rank = (kind: AttentionKind) => ATTENTION_ORDER.indexOf(kind);
  const newest = (item: AttentionItem) => {
    const at = ms(item.since);
    return Number.isNaN(at) ? 0 : at;
  };
  return items.sort((a, b) => rank(a.kind) - rank(b.kind) || newest(b) - newest(a));
}

/** The newest-first order Home lists its few items in. */
export function newestFirst(items: readonly AttentionItem[]): AttentionItem[] {
  const at = (item: AttentionItem) => {
    const value = ms(item.since);
    return Number.isNaN(value) ? 0 : value;
  };
  return [...items].sort((a, b) => at(b) - at(a));
}
