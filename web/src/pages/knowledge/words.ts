/**
 * Knowledge in plain words: what a subject reference names, what each predicate means and how
 * its value reads. The hub names hosts by id inside subjects (`host:<id>`,
 * `container:<host id>/<name>`), so every view passes the same `Names` built from the host list
 * and the entities.
 */
import type { IconName } from "../../ui/icons";
import { browserZone, utcIsoToLocalInput } from "../../ui/localTimes";

/** Host ids and entity ids to the names people know them by. */
export type Names = {
  hosts: Map<string, string>;
  entities: Map<string, string>;
  /** Each host's machine icon, by host id. */
  icons: Map<string, IconName>;
};

/** What a subject reference points at. */
export type Subject =
  | { kind: "host"; hostId: string }
  | { kind: "container" | "unit"; hostId: string; name: string }
  | { kind: "entity"; entityId: string }
  | { kind: "unknown"; raw: string };

/** Reads `host:<id>`, `container:<host id>/<name>`, `unit:<host id>/<name>` or `entity:<id>`. */
export function parseSubject(raw: string): Subject {
  const at = raw.indexOf(":");
  const kind = raw.slice(0, at);
  const rest = raw.slice(at + 1);
  if (kind === "host") return { kind, hostId: rest };
  if (kind === "entity") return { kind, entityId: rest };
  if (kind === "container" || kind === "unit") {
    const slash = rest.indexOf("/");
    if (slash > 0) return { kind, hostId: rest.slice(0, slash), name: rest.slice(slash + 1) };
  }
  return { kind: "unknown", raw };
}

/** The host a subject belongs to, if any. */
export function hostOf(raw: string): string | null {
  const s = parseSubject(raw);
  return s.kind === "host" || s.kind === "container" || s.kind === "unit" ? s.hostId : null;
}

/** A subject's name as a person would say it: "domovoi", "caddy.service", "B2 home-hub". */
export function subjectName(raw: string, names: Names): string {
  const s = parseSubject(raw);
  switch (s.kind) {
    case "host":
      return names.hosts.get(s.hostId) ?? "a removed host";
    case "container":
    case "unit":
      return s.name;
    case "entity":
      return names.entities.get(s.entityId) ?? "a removed thing";
    default:
      return s.raw;
  }
}

/** What kind of thing a subject is, as a quiet word beside its name. */
export function subjectKindWord(raw: string): string {
  const s = parseSubject(raw);
  if (s.kind === "container") return "container";
  if (s.kind === "unit") return "service";
  if (s.kind === "entity") return "named thing";
  return "host";
}

type PredicateInfo = {
  label: string;
  /** For which subjects the owner may state it. */
  on: ReadonlyArray<"host" | "container" | "unit" | "entity">;
  /** Whether stating, accepting or re-checking it asks for the password. */
  password?: boolean;
  /** Observed by Domovoi only; never stated by the owner. */
  observed?: boolean;
  hint: string;
};

const ANY = ["host", "container", "unit", "entity"] as const;

/** Every predicate the hub knows, in the order the form offers them. */
export const PREDICATES: Record<string, PredicateInfo> = {
  role: { label: "Role", on: ANY, hint: "What it is for, in a few words." },
  criticality: { label: "Importance", on: ANY, hint: "How loudly Domovoi raises its problems." },
  owner_note: { label: "Note", on: ANY, hint: "Anything Domovoi should keep in mind." },
  depends_on: { label: "Needs", on: ANY, hint: "Something that must run for this to work." },
  backup_location: { label: "Backed up to", on: ANY, hint: "Where its backups go." },
  data_location: { label: "Keeps data in", on: ANY, hint: "Where it keeps its files." },
  maintenance_window: {
    label: "Maintenance",
    on: ANY,
    hint: "A time when problems are expected. Times are in your local time.",
  },
  never_restart: {
    label: "Never restart",
    on: ["container", "unit"],
    hint: "Domovoi will not restart it on its own.",
  },
  trusted_cidr: {
    label: "Trusted network",
    on: ["host"],
    password: true,
    hint: "A network containment never blocks.",
  },
  management_path: {
    label: "Management path",
    on: ["host"],
    password: true,
    hint: "How you reach this host; confirmed on the host's Safety tab.",
  },
  host_platform: { label: "Platform", on: ["host"], observed: true, hint: "" },
};

/** The plain name of a predicate. */
export function predicateLabel(predicate: string): string {
  return PREDICATES[predicate]?.label ?? predicate;
}

/** Whether a predicate needs the password to state, accept or re-check. */
export function needsPassword(predicate: string): boolean {
  return PREDICATES[predicate]?.password ?? false;
}

const GIB = 1024 ** 3;

function cidrOf(value: unknown): string {
  const v = value as { cidr?: string } | null;
  return v?.cidr ?? JSON.stringify(value);
}

function local(iso: string, zone: string): string {
  const t = utcIsoToLocalInput(iso, zone);
  return `${t.slice(0, 10)} ${t.slice(11, 16)}`;
}

/** A fact's value as one line of text. `null` (purged) reads as "removed". */
export function valueText(
  predicate: string,
  value: unknown,
  names: Names,
  zone = browserZone(),
): string {
  if (value === null || value === undefined) return "removed";
  switch (predicate) {
    case "criticality":
      return value === "critical" ? "Critical" : "Warning";
    case "never_restart":
      return "Yes";
    case "depends_on":
      return subjectName(String(value), names);
    case "trusted_cidr":
    case "management_path":
      return cidrOf(value);
    case "maintenance_window": {
      const w = value as { starts_at: string; ends_at: string; note?: string };
      const from = local(w.starts_at, zone);
      const to = local(w.ends_at, zone);
      const span = `${from} to ${to.slice(0, 10) === from.slice(0, 10) ? to.slice(11) : to}`;
      return w.note ? `${span}, ${w.note}` : span;
    }
    case "host_platform": {
      const p = value as Record<string, string | number>;
      return [
        p.os,
        p.kernel && `kernel ${p.kernel}`,
        p.arch,
        p.cpu_count && `${p.cpu_count} CPUs`,
        p.mem_total_bytes && `${Math.round(Number(p.mem_total_bytes) / GIB)} GiB`,
      ]
        .filter(Boolean)
        .join(" · ");
    }
    default:
      return typeof value === "string" ? value : JSON.stringify(value);
  }
}

/** The relation kinds, said as a verb phrase between two names. */
export const RELATION_VERBS: Record<string, string> = {
  depends_on: "needs",
  runs_on: "runs on",
  routes_to: "routes to",
  stores_on: "stores data on",
  backs_up_to: "backs up to",
  managed_from: "is managed from",
};

/** A relation's verb. */
export function relationVerb(kind: string): string {
  return RELATION_VERBS[kind] ?? kind.replace(/_/g, " ");
}
