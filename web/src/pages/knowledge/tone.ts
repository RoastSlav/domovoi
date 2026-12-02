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
