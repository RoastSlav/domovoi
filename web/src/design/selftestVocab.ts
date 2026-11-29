import { lookup, type StatusMeta, type Table } from "./status";

/** What the helper's firewall self-test is doing on a host, as the hub reports it. */
export type FirewallSelftestState = "unknown" | "not_started" | "running" | "passed" | "failed";

/**
 * The firewall self-test: it proves that replacing a block never lets a blocked address
 * through. Only the firewall actions wait for it; everything else on the host works.
 */
export const FIREWALL_SELFTEST_STATES: Table<FirewallSelftestState> = {
  unknown: {
    label: "Not reported",
    tone: "neutral",
    icon: "dot",
    hint: "The agent is offline or too old to say whether the firewall self-test has run. Firewall actions are offered as before.",
  },
  not_started: {
    label: "Waiting to start",
    tone: "pending",
    icon: "clock",
    hint: "The firewall self-test starts a moment after the enrolled agent starts. Until it has passed, only the firewall actions wait.",
  },
  running: {
    label: "Running",
    tone: "progress",
    icon: "refresh",
    hint: "The firewall self-test is running in the background at low priority. Until it has passed, only the firewall actions wait.",
  },
  passed: {
    label: "Passed",
    tone: "success",
    icon: "check-circle",
    hint: "Replacing a block did not let any packet through on this kernel, so the firewall actions are offered.",
  },
  failed: {
    label: "Failed",
    tone: "danger",
    icon: "alert-circle",
    hint: "The firewall self-test found a leak or could not settle, so the firewall actions stay off on this host. Everything else works.",
  },
};

/** How a self-test state is shown; an unknown word is a neutral pill. */
export function firewallSelftestMeta(state: string): StatusMeta {
  return lookup(FIREWALL_SELFTEST_STATES, state);
}

/** The self-test vocabulary, for the walk in `tone.ts`. */
export const SELFTEST_VOCABULARIES: {
  meta: (value: string) => StatusMeta;
  name: string;
  values: string[];
}[] = [
  {
    name: "Firewall self-test",
    meta: firewallSelftestMeta,
    values: Object.keys(FIREWALL_SELFTEST_STATES),
  },
];
