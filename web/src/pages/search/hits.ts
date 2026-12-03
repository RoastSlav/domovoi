/**
 * One shape for every result, whether the hub found it or the page did: what the row says, its
 * state's tone and icon in the words of the thing's own page, and where it opens.
 */
import type { Schemas } from "../../api/client";
import { hostIconInfo } from "../../ui/hostIcons";
import type { IconName } from "../../ui/icons";
import type { Tone } from "../../ui/Stitch";
import { ago } from "../attention/format";
import { predicateLabel, valueText } from "../knowledge/words";
import { operationLook } from "../operations/tone";
import { ruleSentence } from "../policy/words";
import { outcomeLook as verdictLook } from "../policy/tone";

type HubHit = Schemas["SearchHitDto"];
type Host = Schemas["HostDto"];

/** Every kind of result, in the order groups appear when scores tie. */
export const KINDS = [
  "action",
  "host",
  "incident",
  "operation",
  "note",
  "fact",
  "chat",
  "package",
  "rule",
  "setting",
  "page",
] as const;

/** A kind of result. */
export type Kind = (typeof KINDS)[number];

/** The group heading of each kind. */
export const KIND_LABEL: Record<Kind, string> = {
  action: "Actions",
  host: "Hosts",
  incident: "Incidents",
  operation: "Operations",
  note: "Notes",
  fact: "Facts",
  chat: "Operator chats",
  package: "Packages",
  rule: "Policy rules",
  setting: "Settings",
  page: "Pages",
};

/** One result, ready to draw. */
export type Hit = {
  key: string;
  kind: Kind;
  title: string;
  /** Marked ranges of `title`, in UTF-16 units. */
  marks: ReadonlyArray<readonly [number, number]>;
  /** The quiet line under the title, in parts. */
  meta: string[];
  /** How long ago it happened, said after the meta; not kept with a recent pick, as it ages. */
  when?: string;
  snippet?: string;
  snippetMarks?: ReadonlyArray<readonly [number, number]>;
  /** The state, said as on the thing's page; absent for things without one. */
  state?: { label: string; tone: Tone; icon: IconName };
  /** The tile's icon and thread. */
  icon: IconName;
  tone: Tone;
  /** Where it opens; an "Ask the Operator" hit asks instead. */
  to?: string;
  ask?: string;
  score: number;
};

/** What the hits need to know about hosts: names by id and each host's own icon by name. */
export type HostBook = { byId: Map<string, string>; byName: Map<string, Host> };

/** The book of the loaded hosts. */
export function hostBook(hosts: readonly Host[] | undefined): HostBook {
  return {
    byId: new Map((hosts ?? []).map((h) => [h.id, h.name])),
    byName: new Map((hosts ?? []).map((h) => [h.name, h])),
  };
}

function incidentState(state: string, severity: string | null | undefined): Hit["state"] {
  switch (state) {
    case "open":
      return severity === "critical"
        ? { label: "Open · critical", tone: "red", icon: "alert" }
        : { label: "Open", tone: "ochre", icon: "alert" };
    case "acked":
      return { label: "Acknowledged", tone: "blue", icon: "personCheck" };
    case "muted":
      return { label: "Muted", tone: "soft", icon: "clock" };
    case "pending":
      return { label: "Confirming", tone: "soft", icon: "running" };
    default:
      return { label: "Resolved", tone: "sage", icon: "ok" };
  }
}

const KIND_ICON: Record<Kind, IconName> = {
  action: "plus",
  host: "hosts",
  incident: "incidents",
  operation: "operations",
  note: "note",
  fact: "knowledge",
  chat: "operatorNav",
  package: "packages",
  rule: "policy",
  setting: "settings",
  page: "home",
};

/** The hub's `[start, end]` ranges as pairs; a malformed one is left out. */
function pairs(ranges: number[][]): Array<readonly [number, number]> {
  return ranges.flatMap(([a, b]) => (a !== undefined && b !== undefined ? [[a, b] as const] : []));
}

function when(at: string | null | undefined, now: number): string {
  return at ? ago(at, now) : "";
}

/** A hit from the hub, said the way its own page says it. */
export function fromHub(hit: HubHit, book: HostBook, now: number): Hit {
  const kind = (KINDS as readonly string[]).includes(hit.kind) ? (hit.kind as Kind) : "page";
  const base: Hit = {
    key: `${kind}:${hit.id}`,
    kind,
    title: hit.title,
    marks: pairs(hit.title_marks),
    meta: [],
    snippet: hit.snippet ?? undefined,
    snippetMarks: pairs(hit.snippet_marks),
    icon: KIND_ICON[kind],
    tone: "soft",
    score: hit.score,
  };
  const host = hit.host ?? "";
  const time = when(hit.at, now);
  switch (kind) {
    case "host": {
      const known = book.byName.get(hit.id);
      const online = hit.state === "online";
      return {
        ...base,
        icon: hostIconInfo(known?.icon).icon,
        tone: online ? "sage" : "ochre",
        state: online
          ? { label: "Online", tone: "sage", icon: "ok" }
          : { label: "Offline", tone: "ochre", icon: "alert" },
        meta: [hit.detail ?? "Nothing open"],
        to: `/hosts/${encodeURIComponent(hit.id)}`,
      };
    }
    case "incident": {
      const state = incidentState(hit.state ?? "", hit.detail);
      return {
        ...base,
        state,
        tone: state?.tone ?? "soft",
        meta: [host].filter(Boolean),
        when: time,
        to: `/incidents/${hit.id}`,
      };
    }
    case "operation": {
      // A finished operation's outcome uses the same words as its last status.
      const look = operationLook(hit.state ?? "");
      return {
        ...base,
        state: look,
        tone: look.tone,
        meta: [host].filter(Boolean),
        when: time,
        to: `/operations/${hit.id}`,
      };
    }
    case "note":
      return {
        ...base,
        meta: [host || "Every host", hit.detail ?? ""].filter(Boolean),
        when: time,
        to: `/knowledge/notes/${hit.id}`,
      };
    case "fact": {
      const names = { hosts: book.byId, entities: new Map(), icons: new Map() };
      const fact = hit.fact;
      const title = fact ? `${hit.title} · ${predicateLabel(fact.predicate)}` : hit.title;
      const disputed = hit.state === "disputed";
      const params = new URLSearchParams({ tab: "facts", q: hit.title });
      return {
        ...base,
        title,
        marks: title === hit.title ? base.marks : [],
        tone: disputed ? "ochre" : "soft",
        state: disputed ? { label: "Disputed", tone: "ochre", icon: "alert" } : undefined,
        meta: [fact ? valueText(fact.predicate, fact.value, names) : ""].filter(Boolean),
        when: time,
        to: `/knowledge?${params}`,
      };
    }
    case "chat":
      return {
        ...base,
        meta: [host || "All hosts"],
        when: time,
        to: `/operator/${hit.id}`,
      };
    case "package":
      return {
        ...base,
        meta: [hit.version ? `Version ${hit.version}` : "", hit.detail ?? ""].filter(Boolean),
        to: `/packages/${encodeURIComponent(hit.id)}/${encodeURIComponent(hit.version ?? "")}`,
      };
    case "rule": {
      const rule = hit.rule;
      if (!rule) return { ...base, to: "/policy" };
      const words = ruleSentence(rule, { hosts: book.byId, contracts: new Map() });
      const title =
        rule.note || (words.targets ? `${words.action}: ${words.targets}` : words.action);
      const look = rule.enabled
        ? verdictLook(rule.outcome, rule.locked)
        : { label: "Off", tone: "soft" as const, icon: "pause" as const };
      return {
        ...base,
        title,
        marks: title === hit.title ? base.marks : [],
        state: look,
        tone: look.tone,
        meta: [rule.note ? words.action : "", words.outcome].filter(Boolean),
        to: `/policy?rule=${encodeURIComponent(rule.id)}`,
      };
    }
    default:
      return base;
  }
}
