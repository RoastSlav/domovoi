import type { IncidentSummary } from "../api/types";
import { lookup } from "./status";
import type { Table, Verdict, Severity, IncidentStatus, IncidentGroup, StatusMeta } from "./status";

/** The vocabularies of what needs the operator: verdicts, severities, incident states and the incident list's groups. */

export const VERDICTS: Table<Verdict> = {
  ACTION_NEEDED: {
    label: "Action needed",
    tone: "danger",
    hint: "Something is broken or will break soon; act now.",
    icon: "alert",
  },
  MONITOR: {
    label: "Monitor",
    tone: "warning",
    hint: "Off but not urgent; keep an eye on it.",
    icon: "eye",
  },
  EXPECTED: {
    label: "Expected",
    tone: "neutral",
    hint: "Explained by something intended, like a planned update or a nightly job.",
    icon: "check",
  },
  FIXED: { label: "Fixed", tone: "success", hint: "Already recovered.", icon: "check-circle" },
};

export const SEVERITIES: Table<Severity> = {
  critical: {
    label: "Critical",
    tone: "danger",
    hint: "The check reports a failure that needs attention now.",
    icon: "alert-circle",
  },
  warning: {
    label: "Warning",
    tone: "warning",
    hint: "The check reports something off that is not yet a failure.",
    icon: "alert",
  },
  info: {
    label: "Info",
    tone: "info",
    hint: "The check reports something worth knowing; nothing is wrong.",
    icon: "info",
  },
};

export const INCIDENT_STATUSES: Table<IncidentStatus> = {
  pending: {
    label: "Pending",
    tone: "pending",
    hint: "Just opened; waiting to see whether it clears by itself before anyone is notified.",
    icon: "clock",
  },
  open: {
    label: "Open",
    tone: "danger",
    hint: "The problem is still there and nobody has taken it.",
    icon: "alert-circle",
  },
  acked: {
    label: "Acknowledged",
    tone: "neutral",
    hint: "Someone has seen it; reminders are stopped until it changes.",
    icon: "check",
  },
  muted: {
    label: "Muted",
    tone: "neutral",
    hint: "Notifications are silenced for a while; the incident stays open.",
    icon: "mute",
  },
  resolved: {
    label: "Resolved",
    tone: "success",
    hint: "The problem cleared.",
    icon: "check-circle",
  },
};

/**
 * A pending incident: it failed `seen` runs of the `needed` in a row that confirm it, and
 * nobody is notified until it reaches them. One ok run in between drops it.
 */
function confirmingMeta(seen: number, needed: number): StatusMeta {
  const total = Math.max(needed, 1);
  const done = Math.min(Math.max(seen, 1), total);
  return {
    ...INCIDENT_STATUSES.pending,
    label: `Confirming, ${done} of ${total} runs`,
    hint: `It failed ${done} of the ${total} runs in a row that confirm it. Nobody is notified until it fails the rest; one ok run drops it, and a check that keeps doing that shows up as flapping.`,
  };
}

/**
 * The one pill that says where an incident stands: its status, except that a pending one
 * says how far it is from confirming and an open one shows what triage concluded, once it has.
 */
export function incidentStateMeta(
  incident: Pick<IncidentSummary, "status" | "verdict"> &
    Partial<Pick<IncidentSummary, "confirm_runs_seen" | "confirm_runs_needed">>,
): StatusMeta {
  if (incident.status === "pending") {
    return confirmingMeta(incident.confirm_runs_seen ?? 1, incident.confirm_runs_needed ?? 2);
  }
  return incident.status === "open" && incident.verdict
    ? lookup(VERDICTS, incident.verdict)
    : lookup(INCIDENT_STATUSES, incident.status);
}

export const INCIDENT_GROUPS: Table<IncidentGroup> = {
  needs_action: {
    label: "Action needed",
    tone: "danger",
    hint: "Open, and nobody has taken it. Triage did not call it expected or only worth watching.",
    icon: "alert",
  },
  monitor: {
    label: "Monitor",
    tone: "warning",
    hint: "Open, and triage said to keep an eye on it.",
    icon: "eye",
  },
  pending: {
    label: "Pending",
    tone: "pending",
    hint: "Not confirmed yet. Domovoi alerts if the check keeps failing.",
    icon: "clock",
  },
  expected: {
    label: "Expected",
    tone: "neutral",
    hint: "Open, but intended: triage or a known condition explains it.",
    icon: "check",
  },
  handled: {
    label: "Acknowledged or muted",
    tone: "neutral",
    hint: "Someone has seen it, or silenced it for a while. It still resolves by itself.",
    icon: "mute",
  },
  resolved: {
    label: "Resolved",
    tone: "success",
    hint: "The problem cleared.",
    icon: "check-circle",
  },
};
