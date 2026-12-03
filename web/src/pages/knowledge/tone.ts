/**
 * Words, tones and icons for knowledge: where a fact came from, its state, and why it needs the
 * owner. Every knowledge view reads them from here.
 */
import type { Schemas } from "../../api/client";
import type { Look } from "../operations/tone";
import { PREDICATES } from "./words";

type Fact = Schemas["KnowledgeFactDto"];

/** The states a fact still counts in. */
export const LIVE = ["current", "stale", "disputed"];

/** Whether a fact is the owner's own word. */
export function isOwners(fact: Fact): boolean {
  return fact.source === "user" || fact.source === "imported";
}

/** Where a fact came from. */
export function sourceLook(source: string): Look {
  switch (source) {
    case "user":
      return { label: "Yours", tone: "sage", icon: "personCheck" };
    case "imported":
      return { label: "Imported", tone: "sage", icon: "download" };
    case "discovered":
      return { label: "Seen on the host", tone: "soft", icon: "hosts" };
    case "integration":
      return { label: "From an integration", tone: "soft", icon: "plug" };
    case "inferred":
      return { label: "Inferred", tone: "blue", icon: "question" };
    default:
      return { label: source, tone: "soft", icon: "info" };
  }
}

/**
 * The integration that stated a fact, from its actor: an integration writes as `system:<name>`
 * ("system:home_assistant" reads "Home assistant"). Null when the actor names none.
 */
export function integrationName(actor: string): string | null {
  const name = actor.startsWith("system:") ? actor.slice("system:".length).trim() : "";
  if (!name || name === "integration") return null;
  const words = name.replace(/[_-]+/g, " ");
  return words.charAt(0).toUpperCase() + words.slice(1);
}

/** Where a fact came from, in words, naming the integration when it is known. */
export function sourceWords(fact: Pick<Fact, "source" | "actor">): string {
  if (fact.source !== "integration") return sourceLook(fact.source).label;
  const name = integrationName(fact.actor);
  return name ? `From ${name}` : "From an unnamed integration";
}

/** A fact's state, for a fact that is not simply current. */
export function statusLook(fact: Fact): Look {
  switch (fact.status) {
    case "stale":
      return isOwners(fact)
        ? { label: "Needs a re-check", tone: "ochre", icon: "clock" }
        : { label: "Old reading", tone: "soft", icon: "clock" };
    case "disputed":
      return { label: "Disputed", tone: "ochre", icon: "alert" };
    case "superseded":
      return { label: "Replaced", tone: "soft", icon: "archive" };
    case "retracted":
      return { label: "Withdrawn", tone: "soft", icon: "close" };
    default:
      return { label: "Current", tone: "sage", icon: "ok" };
  }
}

/** Why a fact needs the owner, or null when it does not. */
export type Ask = "proposed" | "disputed" | "stale";

/**
 * Proposals are live facts from Domovoi or an integration that the owner may make their own
 * (observed platform facts are never proposals: they are readings). A dispute needs a choice.
 * An owner's fact past its freshness needs a re-check.
 */
export function askOf(fact: Fact): Ask | null {
  if (!LIVE.includes(fact.status)) return null;
  if (fact.status === "disputed") return "disputed";
  if (PREDICATES[fact.predicate]?.observed) return null;
  if (!isOwners(fact)) return "proposed";
  if (fact.status === "stale") return "stale";
  return null;
}

/** The tag for a fact that needs the owner. */
export function askLook(ask: Ask): Look {
  switch (ask) {
    case "proposed":
      return { label: "Proposed", tone: "blue", icon: "question" };
    case "disputed":
      return { label: "Disputed", tone: "ochre", icon: "alert" };
    case "stale":
      return { label: "Needs a re-check", tone: "ochre", icon: "clock" };
  }
}

/** The stitched thread of a fact's row. */
export function rowTone(fact: Fact): Look["tone"] {
  const ask = askOf(fact);
  if (ask) return askLook(ask).tone;
  if (!LIVE.includes(fact.status)) return "soft";
  return isOwners(fact) ? "sage" : "soft";
}

/** How far a fact can be relied on: 3 the owner's word or seen on the host, 0 no longer live. */
export type Trust = { level: 0 | 1 | 2 | 3; label: string; tone: Look["tone"] };

/**
 * A fact's trust, in three steps. The owner's own word and what the agent saw on the host are
 * firm; an integration's report is good; an inference, an old reading or a dispute is weak.
 */
export function trustOf(fact: Fact): Trust {
  if (!LIVE.includes(fact.status)) {
    return { level: 0, label: statusLook(fact).label, tone: "soft" };
  }
  if (fact.status === "disputed") return { level: 1, label: "Disputed", tone: "ochre" };
  if (fact.status === "stale") {
    return isOwners(fact)
      ? { level: 1, label: "Needs a re-check", tone: "ochre" }
      : { level: 1, label: "Old reading", tone: "ochre" };
  }
  switch (fact.source) {
    case "user":
      return { level: 3, label: "Yours", tone: "sage" };
    case "imported":
      return { level: 3, label: "Imported by you", tone: "sage" };
    case "discovered":
      return { level: 3, label: "Seen on the host", tone: "sage" };
    case "integration":
      return { level: 2, label: sourceWords(fact), tone: "blue" };
    default:
      return { level: 1, label: "Inferred, not confirmed", tone: "blue" };
  }
}

/** When a fact was last known to hold: its last check, else when it was seen. */
export function lastHeld(fact: Fact): string {
  return fact.last_verified_at ?? fact.observed_at;
}
