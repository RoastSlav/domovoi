/**
 * How audit entries read on the "Since your last visit" timeline. Kinds are open strings: only
 * incident, operation, execution, containment and backup entries are shown, and an unknown kind
 * in those families gets a neutral entry instead of being dropped.
 */
import type { Schemas } from "../../api/client";
import type { Look } from "../attention/tone";

/** How one audit entry reads: its badge look and its two lines. */
export type EventText = { look: Look; host: string | null; what: string; detail: string };

const SHOWN = ["incident.", "operation.", "execution.", "containment.", "backup."];

type Detail = Record<string, unknown>;

const KNOWN: Record<string, (d: Detail, actor: string) => Omit<EventText, "host" | "what">> = {
  "execution.proposed": () => ({
    look: { label: "Waiting for you", tone: "blue", icon: "approval" },
    detail: "A plan was proposed and waits for approval",
  }),
  "execution.approved": (_, actor) => ({
    look: {
      label: actor.startsWith("chat:") ? "Approved in chat" : "Approved by you",
      tone: "blue",
      icon: "personCheck",
    },
    detail: "The action started on your approval",
  }),
  "execution.denied": () => ({
    look: { label: "Denied", tone: "soft", icon: "close" },
    detail: "You turned the plan down",
  }),
  "execution.expired": () => ({
    look: { label: "Expired", tone: "ochre", icon: "clock" },
    detail: "Nobody decided before the approval window closed",
  }),
  "execution.dispatched": () => ({
    look: { label: "Sent", tone: "blue", icon: "send" },
    detail: "Handed to the host's agent",
  }),
  "execution.succeeded": () => ({
    look: { label: "Done", tone: "sage", icon: "verified" },
    detail: "The action ran and worked",
  }),
  "execution.failed": () => ({
    look: { label: "Failed", tone: "red", icon: "alert" },
    detail: "The action ran and did not work",
  }),
  "execution.outcome_unknown": () => ({
    look: { label: "Outcome unknown", tone: "red", icon: "alert" },
    detail: "It may have run; nobody knows",
  }),
  "operation.created": () => ({
    look: { label: "Started", tone: "blue", icon: "operations" },
    detail: "An investigation started",
  }),
  "operation.paused": () => ({
    look: { label: "Paused", tone: "ochre", icon: "clock" },
    detail: "The operation paused",
  }),
  "operation.resumed": () => ({
    look: { label: "Resumed", tone: "blue", icon: "running" },
    detail: "The operation carried on",
  }),
  "operation.cancelled": () => ({
    look: { label: "Cancelled", tone: "soft", icon: "close" },
    detail: "The operation was cancelled",
  }),
  "operation.answered": () => ({
    look: { label: "Answered", tone: "blue", icon: "personCheck" },
    detail: "You answered its question",
  }),
  "incident.acked": () => ({
    look: { label: "Acknowledged", tone: "soft", icon: "ok" },
    detail: "Acknowledged",
  }),
  "incident.muted": () => ({
    look: { label: "Muted", tone: "soft", icon: "clock" },
    detail: "Muted for a while",
  }),
  "incident.dismissed": (d) => ({
    look: { label: "Explained", tone: "soft", icon: "shield" },
    detail: typeof d.reason === "string" ? `Dismissed: ${d.reason}` : "Dismissed as expected",
  }),
  "backup.created": (d) => ({
    look: { label: "Completed", tone: "sage", icon: "archive" },
    detail: typeof d.size_bytes === "number" ? `${size(d.size_bytes)} written` : "Backup written",
  }),
  "backup.failed": () => ({
    look: { label: "Failed", tone: "red", icon: "archive" },
    detail: "The nightly backup failed; the previous copy is kept",
  }),
};

function size(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value.toFixed(unit === 0 ? 0 : 1)} ${units[unit]}`;
}

function parse(detail: string): Detail {
  try {
    const value: unknown = JSON.parse(detail);
    return value && typeof value === "object" ? (value as Detail) : {};
  } catch {
    return {};
  }
}

function text(value: unknown): string | null {
  return typeof value === "string" && value ? value : null;
}

/** How an audit entry reads, or null when it is not timeline material. */
export function auditEvent(row: Schemas["AuditRowDto"]): EventText | null {
  if (!SHOWN.some((prefix) => row.kind.startsWith(prefix))) {
    return null;
  }
  const d = parse(row.detail);
  const host = text(d.host);
  const what =
    text(d.contract) ??
    text(d.check) ??
    (row.kind.startsWith("backup.") ? "nightly backup" : null) ??
    row.kind.replace(".", " ");
  const known = KNOWN[row.kind];
  if (known) {
    return { host, what, ...known(d, row.actor) };
  }
  return {
    host,
    what,
    look: { label: "Recorded", tone: "soft", icon: "audit" },
    detail: row.kind,
  };
}
