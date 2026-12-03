/**
 * A recorded or replayed decision in words. The hub sends decisions as loose JSON (`outcome`
 * as `{kind}`, `reason`, the winning rules, the hard limits applied, warnings) or as
 * `{error: code}`; this reads them defensively, so an unexpected shape shows as "unknown"
 * rather than breaking the page.
 */

/** What a decision says, ready to show. */
export type ReadDecision =
  | { error: string }
  | {
      outcome: string;
      reason: string;
      winners: string[];
      limits: string[];
      warnings: string[];
    };

const REASONS: Record<string, string> = {
  default: "no rule matched, so the default applied",
  single_winner: "one rule decided",
  equal_scope_deny: "rules of the same reach disagreed, so the stricter one won",
  incomparable_fallback: "overlapping rules disagreed, so Domovoi asks you",
  locked_deny: "a locked prohibition decided",
};

const LIMITS: Record<string, string> = {
  destructive_never_allowed: "destructive actions never run alone",
  target_not_pinned: "the target was not pinned down",
  safety_fact_unknown: "a safety fact was unknown",
  ceiling_does_not_cover: "the host's ceiling does not cover it",
  containment_unverified: "containment is not verified",
  management_path_uncovered: "the management path is not confirmed",
  containment_target_excluded: "the target is excluded from containment",
  helper_safety_incomplete: "the helper could not work out what is safe",
  autonomy_inactive: "unattended work is paused or on hold",
  agent_runs_as_root: "the agent runs as root",
};

const ERRORS: Record<string, string> = {
  no_published_policy: "no policy was published",
  inputs_unavailable: "the inputs could not be read",
};

const strings = (v: unknown): string[] =>
  Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];

/** Reads a decision from the hub's JSON. */
export function readDecision(value: unknown): ReadDecision | null {
  if (!value || typeof value !== "object") return null;
  const v = value as Record<string, unknown>;
  if (typeof v.error === "string") return { error: v.error };
  const outcome = v.outcome as { kind?: unknown } | string | undefined;
  const kind = typeof outcome === "string" ? outcome : outcome?.kind;
  return {
    outcome: typeof kind === "string" ? kind : "unknown",
    reason: typeof v.reason === "string" ? v.reason : "",
    winners: strings(v.winners),
    limits: strings(v.hard_limits_applied),
    warnings: Array.isArray(v.warnings)
      ? v.warnings.map((w) =>
          typeof w === "object" && w && "kind" in w
            ? String((w as { kind: unknown }).kind)
            : String(w),
        )
      : [],
  };
}

/** Why a decision came out as it did, in one sentence. */
export function reasonWords(reason: string): string {
  return REASONS[reason] ?? reason.replaceAll("_", " ");
}

/** A hard limit in words. */
export function limitWords(limit: string): string {
  return LIMITS[limit] ?? limit.replaceAll("_", " ");
}

/** An evaluator refusal in words. */
export function errorWords(code: string): string {
  return ERRORS[code] ?? code.replaceAll("_", " ");
}

/** The outcome a decision reached, or null for a refusal or nothing. */
export function outcomeOf(value: unknown): string | null {
  const d = readDecision(value);
  return d && "outcome" in d ? d.outcome : null;
}
