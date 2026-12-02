/** What one host's row says: presence, what waits on it, and its tile's tone. */
import type { Schemas } from "../../api/client";
import { hostIconInfo } from "../../ui/hostIcons";
import type { IconName } from "../../ui/icons";
import { ago } from "../attention/format";
import type { Look } from "../attention/tone";

type Host = Schemas["HostDto"];

/** Counts of what waits on a host, from the operations and incidents already loaded. */
export type HostCounts = { approvals: number; critical: number };

/** The row's words and tones. */
export type HostState = {
  icon: IconName;
  presence: string;
  attention: Look & { sub: string };
  /** Whether the host belongs in the short list of hosts with problems. */
  problem: boolean;
};

function plural(n: number, one: string, many: string) {
  return `${n} ${n === 1 ? one : many}`;
}

/** The machine icon: the one the owner chose, else the hub's guess from what the agent reports. */
export function hostIcon(host: Host): IconName {
  return hostIconInfo(host.icon).icon;
}

/** "Online · agent 0.9.4", "Offline · last seen 2 h ago" or "No agent". */
export function presence(host: Host, now: number): string {
  if (host.connected) {
    return host.version ? `Online · agent ${host.version}` : "Online";
  }
  if (host.agent_enrolled) {
    return host.last_seen ? `Offline · last seen ${ago(host.last_seen, now)}` : "Offline";
  }
  return host.kind === "external" ? "External · no agent" : "No agent enrolled";
}

/** What the Attention column says for a host, most serious first. */
export function hostState(host: Host, counts: HostCounts, now: number): HostState {
  const base = { icon: hostIcon(host), presence: presence(host, now) };
  if (host.agent_enrolled && !host.connected) {
    return {
      ...base,
      problem: true,
      attention: { label: "Offline", tone: "red", icon: "alert", sub: "Checks have stopped" },
    };
  }
  if (!host.agent_enrolled && !host.connected && host.kind !== "external") {
    // Nothing reports from this host, so no check can be passing: say that instead.
    return {
      ...base,
      problem: false,
      attention: {
        label: "Not watched",
        tone: "soft",
        icon: "clock",
        sub: "No agent reports here",
      },
    };
  }
  if (counts.critical > 0) {
    return {
      ...base,
      problem: true,
      attention: {
        label: plural(counts.critical, "critical incident", "critical incidents"),
        tone: "red",
        icon: "alert",
        sub: "Needs action",
      },
    };
  }
  if (counts.approvals > 0) {
    return {
      ...base,
      problem: true,
      attention: {
        label: plural(counts.approvals, "approval waiting", "approvals waiting"),
        tone: "blue",
        icon: "approval",
        sub: "Plan ready",
      },
    };
  }
  if (host.protocol_state === "incompatible") {
    return {
      ...base,
      problem: true,
      attention: { label: "Agent too old", tone: "red", icon: "alert", sub: "Update the agent" },
    };
  }
  if (host.open_incidents > 0) {
    return {
      ...base,
      problem: true,
      attention: {
        label: plural(host.open_incidents, "open incident", "open incidents"),
        tone: "ochre",
        icon: "alert",
        sub: "Being watched",
      },
    };
  }
  if (host.first_scan_waiting > 0) {
    return {
      ...base,
      problem: true,
      attention: {
        label: plural(host.first_scan_waiting, "finding to review", "findings to review"),
        tone: "ochre",
        icon: "attention",
        sub: "From the first scan",
      },
    };
  }
  return {
    ...base,
    problem: host.outdated,
    attention: {
      label: "All checks passing",
      tone: "sage",
      icon: "ok",
      sub: host.outdated ? "Agent update available" : "Nothing open",
    },
  };
}
