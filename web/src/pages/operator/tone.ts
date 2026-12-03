/**
 * Every word, tone and icon the Operator area shows for a state lives here, so the panel and the
 * page always say the same thing.
 */
import { ApiError, type Schemas } from "../../api/client";
import type { Tone } from "../../ui/Stitch";
import type { IconName } from "../../ui/icons";
import { describeError } from "../../ui/states";

type StateLook = { tone: Tone; icon: IconName; word: string };

/** How an answer's status reads. A complete answer needs no label. */
export function messageStatus(status: string): StateLook | null {
  switch (status) {
    case "pending":
      return { tone: "blue", icon: "running", word: "Writing" };
    case "failed":
      return { tone: "red", icon: "alert", word: "Failed" };
    case "cancelled":
      return { tone: "soft", icon: "stop", word: "Stopped" };
    default:
      return null;
  }
}

const FAILURE_WORDS: Record<string, string> = {
  busy: "The model is busy: the hourly limit is reached or another answer is running.",
  budget_spent: "The model budget for this period is spent.",
  model_unavailable: "The model could not be reached.",
  triage_off: "Triage is not enabled, so there is no one to answer.",
  interrupted: "The hub restarted while the answer was being written.",
  cancelled: "The answer was stopped before it finished.",
  internal: "Something went wrong while the answer was being written.",
};

/** Plain words for why an answer failed, with the hub's extra detail when it gave one. */
export function failureText(
  message: Pick<Schemas["MessageDto"], "failure" | "failure_detail">,
): string {
  const code = message.failure ?? "internal";
  const words = FAILURE_WORDS[code] ?? FAILURE_WORDS.internal ?? "";
  const base = describeError(new ApiError(0, code, words));
  const detail = message.failure_detail?.trim();
  return detail ? `${base} ${detail}` : base;
}

const TOOL_NAMES: Record<string, string> = {
  docker_ps: "docker ps",
  docker_logs: "docker logs",
  docker_inspect: "docker inspect",
  docker_events: "docker events",
  host_overview: "host overview",
  journal: "journal",
  listening_ports: "listening ports",
  smart_report: "SMART report",
  incident_history: "incident history",
  notes_search: "notes search",
  host_binary: "program check",
  run_read_skill: "read skill",
  search_experience: "past operations",
  list_capabilities: "capability list",
  describe_capability: "capability details",
  request_evidence: "evidence",
};

const TOOL_ACTIVITY: Record<string, string> = {
  docker_ps: "reading containers",
  docker_logs: "reading container logs",
  docker_inspect: "inspecting a container",
  docker_events: "reading container events",
  host_overview: "reading the host overview",
  journal: "reading the journal",
  listening_ports: "reading listening ports",
  smart_report: "reading disk health",
  incident_history: "reading incident history",
  notes_search: "searching notes",
  host_binary: "checking installed programs",
  run_read_skill: "running a read skill",
  search_experience: "searching past operations",
  list_capabilities: "checking what it can read",
  describe_capability: "checking what it can read",
  request_evidence: "asking for evidence",
};

/** The short name of a read the Operator made, such as "docker ps". */
export function toolName(tool: string): string {
  return TOOL_NAMES[tool] ?? tool.replaceAll("_", " ");
}

/** What the Operator is doing while a read runs, such as "reading containers on nas". */
export function toolActivity(tool: string, host: string | null): string {
  const doing = TOOL_ACTIVITY[tool] ?? `reading ${toolName(tool)}`;
  return host ? `${doing} on ${host}` : doing;
}

/** The scope as a label: "All hosts", the host's name, or that the host is gone. */
export function scopeLabel(scope: Schemas["ScopeDto"]): string {
  if (scope.kind === "global") {
    return "All hosts";
  }
  return scope.host_name ?? "Removed host";
}

/** The host a host-scoped conversation reads, or null. */
export function scopeHost(scope: Schemas["ScopeDto"]): string | null {
  return scope.kind === "host" ? (scope.host_name ?? null) : null;
}

const OPERATION_LOOKS: Record<string, StateLook> = {
  queued: { tone: "soft", icon: "clock", word: "Queued" },
  running: { tone: "blue", icon: "running", word: "Running" },
  waiting_approval: { tone: "red", icon: "approval", word: "Needs your approval" },
  waiting_user: { tone: "ochre", icon: "clock", word: "Waiting for you" },
  waiting_agent: { tone: "ochre", icon: "clock", word: "Waiting for the agent" },
  waiting_timer: { tone: "ochre", icon: "clock", word: "Waiting" },
  paused: { tone: "ochre", icon: "clock", word: "Paused" },
  succeeded: { tone: "sage", icon: "ok", word: "Succeeded" },
  failed: { tone: "red", icon: "alert", word: "Failed" },
  escalated: { tone: "ochre", icon: "alert", word: "Handed to you" },
  cancelled: { tone: "soft", icon: "stop", word: "Cancelled" },
};

/** How an attached operation's status reads. */
export function operationStatus(status: string): StateLook {
  return (
    OPERATION_LOOKS[status] ?? {
      tone: "soft",
      icon: "operations",
      word: status.replaceAll("_", " "),
    }
  );
}

/** Whether a host's agent is connected, as a state. */
export function hostPresence(connected: boolean): StateLook {
  return connected
    ? { tone: "sage", icon: "ok", word: "Connected" }
    : { tone: "soft", icon: "clock", word: "Offline" };
}

/** Relative time such as "18 min ago" for an RFC 3339 time. */
export function relativeTime(iso: string, now: number = Date.now()): string {
  const seconds = Math.round((now - new Date(iso).getTime()) / 1000);
  if (!Number.isFinite(seconds)) {
    return "";
  }
  if (seconds < 45) {
    return "just now";
  }
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) {
    return `${minutes} min ago`;
  }
  const hours = Math.round(minutes / 60);
  if (hours < 24) {
    return `${hours} h ago`;
  }
  const days = Math.round(hours / 24);
  return days === 1 ? "yesterday" : `${days} days ago`;
}
