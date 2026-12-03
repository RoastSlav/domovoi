/** The events since the owner's last visit: audit entries, incidents opened or resolved, and explained signals. */
import { useQuery } from "@tanstack/react-query";
import { api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";
import { hostNamer } from "../attention/data";
import { ms } from "../attention/format";
import { severityLook, type Look } from "../attention/tone";
import { auditEvent } from "./eventTone";

/** One entry on the timeline. */
export type TimelineEvent = {
  key: string;
  at: number;
  look: Look;
  host: string | null;
  what: string;
  detail: string;
};

/** Signals known conditions explained, folded into one entry. */
export type Explained = { key: "explained"; count: number; at: number; lines: string[] };

/** The audit, incident and explained-signal queries the timeline reads. */
export function useTimelineSources() {
  const audit = useQuery({
    queryKey: [...keys.audit, "recent"],
    queryFn: () => unwrap(api.GET("/api/v1/audit", { params: { query: { limit: 200 } } })),
  });
  const recent = useQuery({
    queryKey: [...keys.incidents, "recent"],
    queryFn: () => unwrap(api.GET("/api/v1/incidents", { params: { query: { limit: 100 } } })),
  });
  const resolved = useQuery({
    queryKey: [...keys.incidents, "resolved"],
    queryFn: () =>
      unwrap(
        api.GET("/api/v1/incidents", { params: { query: { status: "resolved", limit: 100 } } }),
      ),
  });
  const explained = useQuery({
    queryKey: ["expected-signals", "recent"],
    queryFn: () =>
      unwrap(api.GET("/api/v1/expected-signals", { params: { query: { limit: 500 } } })),
  });
  return { audit, recent, resolved, explained };
}

function incidentEvents(
  incidents: readonly Schemas["IncidentSummary"][],
  since: number,
  name: ReturnType<typeof hostNamer>,
): TimelineEvent[] {
  const seen = new Set<string>();
  const events: TimelineEvent[] = [];
  for (const incident of incidents) {
    if (seen.has(incident.id)) continue;
    seen.add(incident.id);
    const host = name(incident.host_id);
    const opened = ms(incident.opened_at);
    if (opened > since && incident.status !== "pending") {
      events.push({
        key: `open:${incident.id}`,
        at: opened,
        look: severityLook(incident.severity),
        host,
        what: incident.title,
        detail: incident.target ? `Incident opened on ${incident.target}` : "Incident opened",
      });
    }
    const resolvedAt = ms(incident.resolved_at);
    if (resolvedAt > since) {
      events.push({
        key: `resolved:${incident.id}`,
        at: resolvedAt,
        look: { label: "Resolved", tone: "sage", icon: "ok" },
        host,
        what: incident.title,
        detail:
          incident.verdict === "EXPECTED"
            ? "Closed as expected"
            : "Back to normal, incident resolved",
      });
    }
  }
  return events;
}

/** Builds the timeline's events, oldest first, plus the folded explained signals. */
export function buildTimeline(input: {
  since: number;
  audit: readonly Schemas["AuditRowDto"][];
  incidents: readonly Schemas["IncidentSummary"][];
  explained: readonly Schemas["ExpectedSignalDto"][];
  hosts: readonly Schemas["HostDto"][];
}): { events: TimelineEvent[]; explained: Explained | null } {
  const name = hostNamer(input.hosts);
  const events = incidentEvents(input.incidents, input.since, name);
  for (const row of input.audit) {
    const at = ms(row.at);
    if (!(at > input.since)) continue;
    const text = auditEvent(row);
    if (text) {
      events.push({ key: `audit:${row.seq}`, at, ...text, host: name(text.host) });
    }
  }
  events.sort((a, b) => a.at - b.at);

  const recent = input.explained.filter((signal) => ms(signal.observed_at) > input.since);
  if (recent.length === 0) {
    return { events, explained: null };
  }
  const counts = new Map<string, number>();
  for (const signal of recent) {
    const label = [signal.host, signal.check, signal.target].filter(Boolean).join(" ");
    counts.set(label, (counts.get(label) ?? 0) + 1);
  }
  const lines = [...counts.entries()]
    .sort((a, b) => b[1] - a[1])
    .map(([label, count]) => (count > 1 ? `${label} ×${count}` : label));
  const at = Math.max(...recent.map((signal) => ms(signal.observed_at)));
  return { events, explained: { key: "explained", count: recent.length, at, lines } };
}
