/**
 * Words, tones and icons for everything about a host: its agent link, what it can do, its
 * helper's trust, its management paths and its containment. Host presence and helper trust
 * reuse the words Home already shows, so a host reads the same everywhere.
 */
import type { Schemas } from "../../api/client";
import type { IconName } from "../../ui/icons";
import type { Tone } from "../../ui/Stitch";

export { helperLook } from "../attention/tone";
export { hostIcon, hostState, presence } from "../home/hostState";

/** How one state is drawn. */
export type Look = { label: string; tone: Tone; icon: IconName };

type Host = Schemas["HostDto"];

/** The agent link in one word, with an incompatible agent named before anything else. */
export function linkLook(host: Host): Look {
  if (host.connected) {
    return host.outdated
      ? { label: "Online, update available", tone: "sage", icon: "ok" }
      : { label: "Online", tone: "sage", icon: "ok" };
  }
  if (host.protocol_state === "incompatible") {
    return { label: "Upgrade required", tone: "red", icon: "alert" };
  }
  if (host.protocol_state === "expected_incompatible") {
    return { label: "Needs an upgrade to reconnect", tone: "ochre", icon: "alert" };
  }
  if (host.agent_enrolled) return { label: "Offline", tone: "red", icon: "alert" };
  if (host.kind === "external") return { label: "External", tone: "soft", icon: "info" };
  return { label: "No agent", tone: "soft", icon: "clock" };
}

/** The kind of host in words. */
export function kindWord(kind: string): string {
  switch (kind) {
    case "local":
      return "This hub's machine";
    case "remote":
      return "Remote host";
    case "container_agent":
      return "Agent in a container";
    case "external":
      return "External (no agent)";
    default:
      return kind;
  }
}

/** Whether a capability can be offered now, in a few words. */
export function capabilityLook(state: string): Look {
  switch (state) {
    case "available":
      return { label: "Available", tone: "sage", icon: "ok" };
    case "not_installed":
      return { label: "Not installed", tone: "soft", icon: "packages" };
    case "disabled_by_hub":
      return { label: "Switched off here", tone: "soft", icon: "close" };
    case "not_allowed_on_host":
      return { label: "Not allowed by the host", tone: "ochre", icon: "shield" };
    case "unavailable":
      return { label: "Unavailable", tone: "ochre", icon: "alert" };
    case "host_unknown":
      return { label: "Host not seen yet", tone: "soft", icon: "clock" };
    case "host_absent":
      return { label: "Host offline", tone: "red", icon: "alert" };
    case "host_incompatible":
      return { label: "Agent needs an upgrade", tone: "red", icon: "alert" };
    default:
      return { label: state.replaceAll("_", " "), tone: "soft", icon: "info" };
  }
}

/** A management path's state. */
export function pathLook(state: string): Look {
  switch (state) {
    case "confirmed":
      return { label: "Confirmed by you", tone: "sage", icon: "personCheck" };
    case "stale":
      return { label: "Confirmation too old", tone: "ochre", icon: "clock" };
    case "unconfirmed":
      return { label: "Not confirmed", tone: "ochre", icon: "alert" };
    case "candidate":
      return { label: "Suggested", tone: "blue", icon: "info" };
    default:
      return { label: state, tone: "soft", icon: "info" };
  }
}

/** The containment gate as the helper last reported it. */
export function gateLook(state: string | undefined): Look {
  switch (state) {
    case "open":
      return { label: "Ready", tone: "sage", icon: "ok" };
    case "blocked_leak":
      return { label: "Blocked: it could leak", tone: "red", icon: "alert" };
    case "blocked_untested":
      return { label: "Blocked: not tested yet", tone: "ochre", icon: "clock" };
    default:
      return { label: "Not known: refresh to ask", tone: "soft", icon: "info" };
  }
}

/** A firewall block's phase. */
export function blockLook(phase: string): Look {
  switch (phase) {
    case "queued":
    case "applying":
    case "confirming":
      return { label: phase === "queued" ? "Queued" : "Applying", tone: "blue", icon: "running" };
    case "applied":
    case "confirmed":
      return { label: "In place", tone: "red", icon: "shield" };
    case "rolling_back":
      return { label: "Being removed", tone: "blue", icon: "running" };
    case "rolled_back":
      return { label: "Removed", tone: "sage", icon: "ok" };
    case "expired":
      return { label: "Expired", tone: "soft", icon: "clock" };
    case "lost":
      return { label: "Lost", tone: "ochre", icon: "alert" };
    case "outcome_unknown":
      return { label: "Outcome unknown", tone: "ochre", icon: "question" };
    case "failed":
      return { label: "Failed", tone: "red", icon: "alert" };
    default:
      return { label: phase.replaceAll("_", " "), tone: "soft", icon: "info" };
  }
}

/** The firewall self-test. */
export function selftestLook(state: string): Look {
  switch (state) {
    case "passed":
      return { label: "Passed", tone: "sage", icon: "ok" };
    case "running":
      return { label: "Running", tone: "blue", icon: "running" };
    case "failed":
      return { label: "Failed", tone: "red", icon: "alert" };
    case "not_started":
      return { label: "Not started", tone: "soft", icon: "clock" };
    default:
      return { label: "Not known", tone: "soft", icon: "info" };
  }
}

/** A log line's level as a tone. */
export function levelTone(level: string): Tone {
  switch (level.toLowerCase()) {
    case "error":
      return "red";
    case "warn":
      return "ochre";
    case "debug":
    case "trace":
      return "soft";
    default:
      return "blue";
  }
}

/** Host names the hub accepts: lower-case letters, digits and dashes, starting with a letter or digit. */
export function nameProblem(name: string): string | undefined {
  if (name.length === 0) return "Type a name.";
  if (name.length > 63) return "Keep it to 63 characters.";
  if (!/^[a-z0-9][a-z0-9-]*$/.test(name)) {
    return "Use lower-case letters, digits and dashes, starting with a letter or digit.";
  }
  return undefined;
}
