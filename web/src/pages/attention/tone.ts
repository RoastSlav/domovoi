/**
 * Every state word, tone and icon Home and Attention show. One mapping per state, so the same
 * state reads the same everywhere.
 */
import type { Schemas } from "../../api/client";
import type { IconName } from "../../ui/icons";
import type { Tone } from "../../ui/Stitch";

/** A word, its tone and its icon: how one state is shown. */
export type Look = { label: string; tone: Tone; icon: IconName };

/** The kinds of thing that wait for the owner, in order of urgency. */
export const ATTENTION_ORDER = [
  "approval",
  "question",
  "unknown",
  "critical",
  "offline",
  "paused",
  "warning",
  "advisory",
] as const;

/** One kind of thing that waits for the owner. */
export type AttentionKind = (typeof ATTENTION_ORDER)[number];

/** The kinds important enough for Home's "Needs you". */
export const HOME_KINDS: ReadonlySet<AttentionKind> = new Set([
  "approval",
  "question",
  "unknown",
  "critical",
  "offline",
]);

/** How a kind is named, grouped and acted on. */
export type KindLook = {
  /** The row's kind label. */
  label: string;
  /** The group heading on the Attention page. */
  group: string;
  icon: IconName;
  /** The tag in the row's meta line. */
  tag: Look;
  /** The one button: it only navigates. */
  action: string;
  primary: boolean;
};

/** Kind -> label, group, tag and action. */
export const KIND: Record<AttentionKind, KindLook> = {
  approval: {
    label: "Approval",
    group: "Approvals",
    icon: "approval",
    tag: { label: "Plan ready", tone: "blue", icon: "approval" },
    action: "Review plan",
    primary: true,
  },
  question: {
    label: "Question",
    group: "Questions",
    icon: "operator",
    tag: { label: "Waiting for you", tone: "blue", icon: "clock" },
    action: "Open question",
    primary: false,
  },
  unknown: {
    label: "Unknown",
    group: "Unknown outcomes",
    icon: "alert",
    tag: { label: "Outcome unknown", tone: "red", icon: "alert" },
    action: "Open operation",
    primary: false,
  },
  critical: {
    label: "Incident",
    group: "Critical incidents",
    icon: "incidents",
    tag: { label: "Critical", tone: "red", icon: "alert" },
    action: "Open incident",
    primary: false,
  },
  offline: {
    label: "Offline",
    group: "Offline hosts",
    icon: "hosts",
    tag: { label: "Offline", tone: "red", icon: "alert" },
    action: "Open host",
    primary: false,
  },
  paused: {
    label: "Paused",
    group: "Paused operations",
    icon: "clock",
    tag: { label: "Paused", tone: "ochre", icon: "clock" },
    action: "Open operation",
    primary: false,
  },
  warning: {
    label: "Incident",
    group: "Warning incidents",
    icon: "incidents",
    tag: { label: "Warning", tone: "ochre", icon: "alert" },
    action: "Open incident",
    primary: false,
  },
  advisory: {
    label: "Advisory",
    group: "Advisories",
    icon: "digest",
    tag: { label: "Advisory", tone: "soft", icon: "digest" },
    action: "Open",
    primary: false,
  },
};

/** Why an operation is paused. */
export function pauseWords(reason: Schemas["PauseReasonDto"] | null | undefined): string {
  switch (reason?.type) {
    case "budget":
      return reason.exhausted ? `The ${reason.exhausted} budget is spent` : "A budget is spent";
    case "outcome_unknown":
      return "An action may have run; nobody knows";
    case "manual":
      return "Paused by you";
    case "error":
      return reason.message ?? "Stopped by an error";
    default:
      return "Paused";
  }
}

/** Running operation status. */
export function operationLook(status: string): Look {
  if (status === "queued") return { label: "Queued", tone: "soft", icon: "clock" };
  if (status === "waiting_agent") return { label: "Waiting", tone: "blue", icon: "clock" };
  if (status === "waiting_timer") return { label: "Waiting", tone: "blue", icon: "clock" };
  return { label: "Running", tone: "blue", icon: "running" };
}

/** The helper's trust state, from its key and attestation. */
export function helperLook(helper: Schemas["HelperDto"]): Look & { sub: string } {
  if (helper.helper.state === "error") {
    return { label: "Helper error", tone: "red", icon: "alert", sub: "The agent reports a fault" };
  }
  switch (helper.key_state) {
    case "no_helper":
      return { label: "No helper", tone: "soft", icon: "shield", sub: "Read-only checks" };
    case "not_pinned":
      return {
        label: "Key not pinned",
        tone: "ochre",
        icon: "key",
        sub: "Pin it on the host page",
      };
    case "changed":
      return {
        label: "Key changed",
        tone: "red",
        icon: "alert",
        sub: "Not trusted until reviewed",
      };
    default:
      break;
  }
  if (helper.attestation.state === "verified") {
    return { label: "Trusted", tone: "sage", icon: "ok", sub: "Key pinned" };
  }
  if (helper.attestation.state === "stale") {
    return { label: "Check is old", tone: "ochre", icon: "clock", sub: "Key pinned" };
  }
  return { label: "Not verified", tone: "ochre", icon: "alert", sub: "Key pinned" };
}

/** Verdict and severity words are owned by the incidents area, so a state reads the same everywhere. */
export { severityLook, verdictLook } from "../incidents/tone";
