/**
 * One word, tone and icon for each policy state, shared by every policy view. Red stays for what
 * needs the owner (a paused hub, a tripped breaker); a prohibition is calm, not alarming.
 */
import type { Look } from "../hosts/tone";

/** What a rule decides. `locked` marks an absolute prohibition. */
export function outcomeLook(outcome: string, locked = false): Look {
  if (locked) return { label: "Never, locked", tone: "soft", icon: "lock" };
  if (outcome === "allow") return { label: "On its own", tone: "sage", icon: "play" };
  if (outcome === "require_approval") return { label: "Asks you", tone: "blue", icon: "approval" };
  if (outcome === "deny") return { label: "Never", tone: "soft", icon: "stop" };
  if (outcome === "unavailable") return { label: "Cannot decide", tone: "ochre", icon: "question" };
  return { label: outcome, tone: "soft", icon: "info" };
}

/** The thread a rule's row carries: sage when it acts alone, blue when it asks, linen otherwise. */
export function ruleTone(rule: { outcome: string; locked: boolean; enabled: boolean }) {
  if (!rule.enabled || rule.locked) return undefined;
  if (rule.outcome === "allow") return "sage" as const;
  if (rule.outcome === "require_approval") return "blue" as const;
  return undefined;
}

const FINDING_WORDS: Record<string, string> = {
  equal_scope_conflict: "Same reach, different decision",
  incomparable_conflict: "Overlap with no clear winner",
  ineffective_under_lock: "Never applies under a lock",
  target_outside_every_ceiling: "No host allows this unattended",
};

/** A review finding's kind in words. */
export function findingWord(kind: string): string {
  return FINDING_WORDS[kind] ?? kind.replaceAll("_", " ");
}

/** A re-run decision compared with what was recorded. */
export function comparisonLook(comparison: string): Look {
  if (comparison === "same") return { label: "Same", tone: "soft", icon: "check" };
  if (comparison === "changed") return { label: "Changed", tone: "ochre", icon: "alert" };
  return { label: "Cannot re-run", tone: "soft", icon: "question" };
}

/** Whether a recorded step could be judged. */
export function recordLook(status: string): Look {
  if (status === "evaluated") return { label: "Judged", tone: "sage", icon: "ok" };
  if (status === "unevaluable") return { label: "Inputs missing", tone: "ochre", icon: "question" };
  return { label: "Skipped", tone: "soft", icon: "info" };
}

const RECORD_REASONS: Record<string, string> = {
  contract_unknown: "the action is not in the hub's catalogue",
  contract_version_invalid: "the action's version is not known",
  target_kind_unsupported: "policy cannot name this kind of target",
  target_unresolved: "the target could not be pinned down",
  inputs_missing: "what it would be judged on was missing",
  late: "recorded late",
  serialization_failed: "it could not be stored",
  too_large: "too large to store",
};

/** Why a step was not judged, or was judged late, in words. */
export function recordReasonWord(reason: string): string {
  return RECORD_REASONS[reason] ?? reason.replaceAll("_", " ");
}

/** What a locked change did, in words. */
export function lockChangeWord(change: string): string {
  if (change === "created") return "new locked prohibition";
  if (change === "edited") return "locked prohibition changed";
  if (change === "unlocked") return "unlocked";
  if (change === "removed") return "locked prohibition removed";
  return change;
}
