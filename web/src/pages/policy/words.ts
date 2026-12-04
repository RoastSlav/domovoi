/**
 * Rules in plain words. A rule reads as one sentence: what it covers, where, what Domovoi does
 * and when it applies. Pure functions, so every page says a rule the same way.
 */
import { browserZone, utcClockToLocal } from "../../ui/localTimes";
import type { Rule } from "./queries";

/** Host ids to names and contract ids to their titles, from the host list and capabilities. */
export type Names = {
  hosts: ReadonlyMap<string, string>;
  contracts: ReadonlyMap<string, string>;
};

const EFFECT_WORDS: Record<string, string> = {
  read: "Anything that only looks",
  mutate: "Any change",
  contain: "Any containment",
  destructive: "Anything destructive",
};

const CATEGORY_WORDS: Record<string, string> = {
  "unit.lifecycle": "Starting and stopping services",
  "unit.observe": "Looking at services",
  "container.lifecycle": "Starting and stopping containers",
  "container.observe": "Looking at containers",
  "firewall.contain": "Blocking network sources",
  "firewall.observe": "Looking at firewall blocks",
  "package.manage": "Changing packages",
  "package.observe": "Looking at packages",
  "skill.read": "Skills that only look",
  "skill.mutate": "Skills that change things",
  "skill.destructive": "Destructive skills",
  "host.observe": "Looking at the host",
  "disk.observe": "Looking at disks",
  "network.observe": "Looking at the network",
  "knowledge.observe": "Reading what Domovoi knows",
};

/** The effect classes a rule can name, in rising risk. */
export const EFFECTS = ["read", "mutate", "contain", "destructive"] as const;

/** An effect class in words. */
export function effectWord(effect: string): string {
  return EFFECT_WORDS[effect] ?? `Effect ${effect}`;
}

/** A category in words, or the raw key when it has none. */
export function categoryWord(category: string): string {
  return CATEGORY_WORDS[category] ?? `Actions in ${category}`;
}

/** What a rule covers, as the start of its sentence. */
export function actionWords(capability: Rule["capability"], names: Names): string {
  switch (capability.kind) {
    case "any":
      return "Any action";
    case "effect":
      return effectWord(capability.effect);
    case "category":
      return categoryWord(capability.category);
    case "contract":
      return names.contracts.get(capability.contract) ?? capability.contract;
  }
}

/** Where a rule applies: "All hosts", a host's name, or a host that has since gone. */
export function hostWords(host: Rule["host"], names: Names): string {
  if (host.kind === "all") return "All hosts";
  return names.hosts.get(host.host_id) ?? "A removed host";
}

/** The things a rule names, or null when it covers any target. */
export function targetWords(targets: Rule["targets"]): string | null {
  return targets.kind === "exact" ? targets.names.join(", ") : null;
}

/** A duration in seconds as minutes or hours, the way a person says it. */
export function durationWords(secs: number): string {
  if (secs < 60) return `${secs} s`;
  if (secs < 3600) return `${Math.round(secs / 60)} min`;
  const hours = secs / 3600;
  return `${Number.isInteger(hours) ? hours : hours.toFixed(1)} h`;
}

/**
 * One condition as a clause: "only 04:00–08:00", "at most 3 an hour". The hub reads a time window
 * in `zone` (UTC); it is shown in `viewZone`, the viewer's own time.
 */
export function conditionWords(
  condition: NonNullable<Rule["conditions"]>[number],
  zone = "UTC",
  viewZone = browserZone(),
) {
  switch (condition.kind) {
    case "time_window":
      if (zone !== "UTC") return `only ${condition.start}–${condition.end} ${zone}`;
      return `only ${utcClockToLocal(condition.start, viewZone)}–${utcClockToLocal(condition.end, viewZone)}`;
    case "max_rate":
      return condition.max_per_hour === 1
        ? "at most once an hour"
        : `at most ${condition.max_per_hour} an hour`;
    case "arg_constraint":
      return `only when ${condition.arg} is ${condition.op === "int_at_most" ? "at most" : "at least"} ${condition.value}`;
    case "requires_fact":
      return `only when ${condition.fact} is known to be ${condition.expected ? "true" : "false"}`;
    case "max_ttl":
      return `permission lasts at most ${durationWords(condition.max_ttl_secs)}`;
  }
}

/** What Domovoi does when the rule decides, as the sentence says it. */
export function outcomeWords(outcome: string): string {
  if (outcome === "allow") return "does it on its own";
  if (outcome === "require_approval") return "asks you first";
  if (outcome === "deny") return "never";
  return outcome;
}

/** A rule's sentence in parts, so a page can set the action and outcome in bold. */
export type Sentence = {
  action: string;
  targets: string | null;
  outcome: string;
  conditions: string[];
};

/** The rule as a sentence. */
export function ruleSentence(
  rule: Rule,
  names: Names,
  zone = "UTC",
  viewZone = browserZone(),
): Sentence {
  return {
    action: actionWords(rule.capability, names),
    targets: targetWords(rule.targets),
    outcome: rule.locked ? "never, and nothing overrides it" : outcomeWords(rule.outcome),
    conditions: (rule.conditions ?? []).map((c) => conditionWords(c, zone, viewZone)),
  };
}

/** The whole sentence as plain text, for labels and tests. */
export function sentenceText(s: Sentence): string {
  const head = s.targets ? `${s.action}: ${s.targets}` : s.action;
  const tail = s.conditions.length ? `, ${s.conditions.join(", ")}` : "";
  return `${head} — ${s.outcome}${tail}.`;
}

/** Rules under one host heading. */
export type RuleGroup = { key: string; hostId: string | null; name: string; rules: Rule[] };

/** Rules grouped by where they apply: all hosts first, then hosts by name; locked rules lead. */
export function groupByHost(rules: readonly Rule[], names: Names): RuleGroup[] {
  const groups = new Map<string, RuleGroup>();
  for (const rule of rules) {
    const hostId = rule.host.kind === "host" ? rule.host.host_id : null;
    const key = hostId ?? "all";
    const group = groups.get(key) ?? { key, hostId, name: hostWords(rule.host, names), rules: [] };
    group.rules.push(rule);
    groups.set(key, group);
  }
  const list = [...groups.values()];
  // Locked prohibitions first, then never, asks, on its own: the verdicts read in bands.
  const bands: Record<string, number> = { deny: 1, require_approval: 2, allow: 3 };
  const rank = (r: Rule) => (r.locked ? 0 : (bands[r.outcome] ?? 3));
  for (const g of list) g.rules.sort((a, b) => rank(a) - rank(b));
  return list.sort((a, b) =>
    a.hostId === null ? -1 : b.hostId === null ? 1 : a.name.localeCompare(b.name),
  );
}

/** How a draft differs from what it replaces, by rule id. */
export type RuleDiff = {
  added: Rule[];
  removed: Rule[];
  changed: { before: Rule; after: Rule }[];
};

/** The same rule written two ways compares equal: defaults filled, keys in one order. */
function canonical(rule: Rule): string {
  const { conditions = [], note = "", ...rest } = rule;
  const sorted = Object.fromEntries(Object.entries({ ...rest, conditions, note }).sort());
  return JSON.stringify(sorted);
}

/** What was added, removed and changed between two rule sets. */
export function diffRules(before: readonly Rule[], after: readonly Rule[]): RuleDiff {
  const old = new Map(before.map((r) => [r.id, r]));
  const now = new Map(after.map((r) => [r.id, r]));
  return {
    added: after.filter((r) => !old.has(r.id)),
    removed: before.filter((r) => !now.has(r.id)),
    changed: after.flatMap((r) => {
      const was = old.get(r.id);
      return was && canonical(was) !== canonical(r) ? [{ before: was, after: r }] : [];
    }),
  };
}

/** What a draft changes, in a few words: "1 new, 2 changed", or that nothing differs yet. */
export function changeWords(diff: ReturnType<typeof diffRules>): string {
  const parts = [
    diff.added.length && `${diff.added.length} new`,
    diff.changed.length && `${diff.changed.length} changed`,
    diff.removed.length && `${diff.removed.length} removed`,
  ].filter(Boolean);
  return parts.length === 0 ? "nothing differs yet" : parts.join(", ");
}

/** Whether replacing `before` with `after` touches a locked prohibition (the hub then asks for the password). */
export function touchesLock(before: readonly Rule[], after: readonly Rule[]): boolean {
  const diff = diffRules(before, after);
  return (
    diff.added.some((r) => r.locked) ||
    diff.removed.some((r) => r.locked) ||
    diff.changed.some((c) => c.before.locked || c.after.locked)
  );
}

/** A rule id the hub accepts (1–64 of `[A-Za-z0-9_.:-]`, starting with a letter or digit), unused so far. */
export function newRuleId(rule: Rule, names: Names, taken: ReadonlySet<string>): string {
  const words = [rule.outcome === "require_approval" ? "ask" : rule.outcome];
  words.push(actionWords(rule.capability, names));
  if (rule.host.kind === "host") words.push(hostWords(rule.host, names));
  const base =
    words
      .join("-")
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "")
      .slice(0, 56) || "rule";
  let id = base;
  for (let n = 2; taken.has(id); n += 1) id = `${base}-${n}`;
  return id;
}

/** Whether a rule id fits the hub's grammar. */
export function ruleIdProblem(id: string): string | undefined {
  if (!id) return "Give the rule a name.";
  if (id.length > 64) return "At most 64 characters.";
  if (!/^[A-Za-z0-9][A-Za-z0-9_.:-]*$/.test(id))
    return "Letters, digits and _ . : - only, starting with a letter or digit.";
  return undefined;
}

/** Who did something: the one account is "you"; anything else (the hub, a chat user) as named. */
export function actorWords(who: string | null | undefined): string {
  if (!who) return "someone";
  // The hub names its one account as `user:<id>` or by the bare id.
  const id = who.startsWith("user:") ? who.slice(5) : who;
  return /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(id) ? "you" : who;
}
