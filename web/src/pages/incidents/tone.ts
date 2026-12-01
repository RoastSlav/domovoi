/**
 * Words, tones and icons for every incident and operation state shown in this area. Each page
 * and row reads them from here so a state always looks the same.
 */
import type { Schemas } from "../../api/client";
import type { IconName } from "../../ui/icons";
import type { Tone } from "../../ui/Stitch";

/** How one state is drawn: a word, a tone and an icon, and an optional plain hint. */
export type Look = { label: string; tone: Tone; icon: IconName };

type Incident = Schemas["IncidentSummary"];

/** Checks whose known conditions need the owner's password (security and kernel errors). */
export function isGuardedCheck(check: string): boolean {
  return check.startsWith("security.") || check === "kernel.errors";
}

/**
 * Whether an incident waits on the owner now: open with ACTION_NEEDED or FIXED, or critical with
 * no verdict yet. A warning with no verdict waits for triage, as on Home.
 */
export function needsAction(incident: Incident): boolean {
  if (incident.status !== "open") {
    return false;
  }
  if (!incident.verdict) {
    return incident.severity === "critical";
  }
  return incident.verdict === "ACTION_NEEDED" || incident.verdict === "FIXED";
}

/** The verdict, the strongest signal on a row. A missing verdict depends on the state. */
export function verdictLook(incident: Incident): Look {
  switch (incident.verdict) {
    case "ACTION_NEEDED":
      return { label: "Needs action", tone: "red", icon: "alert" };
    case "MONITOR":
      return { label: "Watching", tone: "blue", icon: "gauge" };
    case "EXPECTED":
      return { label: "Expected", tone: "sage", icon: "ok" };
    case "FIXED":
      return { label: "Fixed", tone: "sage", icon: "verified" };
    default:
      if (incident.status === "pending") {
        return { label: "Confirming", tone: "soft", icon: "running" };
      }
      if (incident.status === "resolved") {
        return { label: "No verdict", tone: "soft", icon: "info" };
      }
      if (incident.severity === "critical") {
        return { label: "Needs a look", tone: "red", icon: "alert" };
      }
      return { label: "Not looked at yet", tone: "ochre", icon: "clock" };
  }
}

/** Severity, shown as quiet status text next to the verdict. */
export function severityLook(severity: string): Look {
  switch (severity) {
    case "critical":
      return { label: "Critical", tone: "red", icon: "alert" };
    case "warning":
      return { label: "Warning", tone: "ochre", icon: "alert" };
    default:
      return { label: "Info", tone: "soft", icon: "info" };
  }
}

/** Formats a clock time in the viewer's zone, such as 14:00. */
export function clock(iso: string): string {
  return new Date(iso).toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
  });
}

/** The incident's state in words, with the mute end and the confirmation count where they apply. */
export function stateLook(incident: Incident): Look {
  switch (incident.status) {
    case "open":
      return { label: "Open", tone: "ochre", icon: "alert" };
    case "acked":
      return { label: "Acknowledged", tone: "blue", icon: "personCheck" };
    case "muted":
      return {
        label: incident.muted_until ? `Muted until ${clock(incident.muted_until)}` : "Muted",
        tone: "soft",
        icon: "clock",
      };
    case "pending":
      return {
        label: `Confirming, ${incident.confirm_runs_seen} of ${incident.confirm_runs_needed} runs`,
        tone: "soft",
        icon: "running",
      };
    case "resolved":
      return { label: "Resolved", tone: "sage", icon: "ok" };
    default:
      return { label: incident.status, tone: "soft", icon: "info" };
  }
}

/** An operation's state, for the work attached to an incident. */
export function operationLook(status: string): Look {
  switch (status) {
    case "queued":
      return { label: "Queued", tone: "soft", icon: "clock" };
    case "running":
      return { label: "Running", tone: "blue", icon: "running" };
    case "waiting_approval":
      return { label: "Waiting for your approval", tone: "red", icon: "approval" };
    case "waiting_user":
      return { label: "Waiting for your answer", tone: "red", icon: "operator" };
    case "waiting_agent":
      return { label: "Waiting for the agent", tone: "blue", icon: "hosts" };
    case "waiting_timer":
      return { label: "Waiting", tone: "blue", icon: "clock" };
    case "paused":
      return { label: "Paused", tone: "ochre", icon: "stop" };
    case "succeeded":
      return { label: "Succeeded", tone: "sage", icon: "ok" };
    case "failed":
      return { label: "Failed", tone: "red", icon: "alert" };
    case "escalated":
      return { label: "Handed to you", tone: "ochre", icon: "alert" };
    case "cancelled":
      return { label: "Cancelled", tone: "soft", icon: "close" };
    default:
      return { label: status, tone: "soft", icon: "info" };
  }
}

/** Whether an operation has finished. */
export function operationDone(status: string): boolean {
  return ["succeeded", "failed", "escalated", "cancelled"].includes(status);
}

/** The last investigation's outcome, in words. */
export function triageLook(kind: string): Look {
  switch (kind) {
    case "report":
      return { label: "Report written", tone: "sage", icon: "ok" };
    case "cached":
      return { label: "Earlier report reused", tone: "blue", icon: "archive" };
    case "skipped":
      return { label: "Investigation skipped", tone: "ochre", icon: "stop" };
    case "failed":
      return { label: "Investigation failed", tone: "red", icon: "alert" };
    default:
      return { label: kind, tone: "soft", icon: "info" };
  }
}

/** A timeline entry's badge: firings, state changes, people's actions and investigations. */
export function timelineLook(kind: string): Look {
  if (kind.startsWith("triage.")) {
    return { label: "Investigation", tone: "blue", icon: "operator" };
  }
  switch (kind) {
    case "incident.created":
      return { label: "Fired", tone: "ochre", icon: "alert" };
    case "incident.grouped":
      return { label: "Grouped", tone: "soft", icon: "incidents" };
    case "status.changed":
      return { label: "State changed", tone: "blue", icon: "running" };
    case "severity.changed":
      return { label: "Severity changed", tone: "ochre", icon: "alert" };
    case "human.action":
      return { label: "You acted", tone: "blue", icon: "personCheck" };
    case "human.dismissed":
      return { label: "Dismissed", tone: "sage", icon: "personCheck" };
    case "first_scan.decided":
      return { label: "First scan decided", tone: "sage", icon: "personCheck" };
    case "known_condition.not_applied":
      return { label: "Known condition not applied", tone: "ochre", icon: "shield" };
    default:
      return { label: "Event", tone: "soft", icon: "clock" };
  }
}

/**
 * The hub writes a person's actions as "acked by user:<id>". There is one owner account, so in
 * the owner's own UI that person is "you"; ids never reach the screen.
 */
export function timelineSummary(summary: string): string {
  const by = String.raw`by user:[^\s:]+`;
  const rules: Array<[RegExp, (m: RegExpMatchArray) => string]> = [
    [new RegExp(`^acked ${by}$`), () => "Acknowledged by you"],
    [new RegExp(`^muted ${by} until (.+)$`), (m) => `Muted by you until ${clockOf(m[1] ?? "")}`],
    [new RegExp(`^unmuted ${by}$`), () => "Unmuted by you"],
    [new RegExp(`^dismissed ${by}: (.+)$`), (m) => `Dismissed as expected by you: ${m[1] ?? ""}`],
    [new RegExp(`^cleared ${by}$`), () => "Questions cleared by you"],
    [new RegExp(`^reviewed ${by}: (.+)$`), (m) => `Reviewed by you: ${m[1] ?? ""}`],
  ];
  for (const [pattern, words] of rules) {
    const match = summary.match(pattern);
    if (match) return words(match);
  }
  return summary.replace(new RegExp(by, "g"), "by you");
}

/** "19:46" for an RFC 3339 time, or the text unchanged when it is not one. */
function clockOf(text: string): string {
  const at = new Date(text);
  if (Number.isNaN(at.getTime())) return text;
  return at.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hourCycle: "h23" });
}
