/**
 * How audit entries read. Kinds are open strings (`group.verb`), so every entry gets words: a
 * known kind its own sentence, any other kind its group's name and its verb. The tone comes from
 * the verb, so a new `*.failed` kind still reads red.
 */
import type { Schemas } from "../../api/client";
import type { IconName } from "../../ui/icons";
import type { Tone } from "../../ui/Stitch";

export type Row = Schemas["AuditRowDto"];
export type Detail = Record<string, unknown>;

/** A kind group the Area filter offers: the prefix, its name and its icon. */
export type Group = { key: string; label: string; one: string; icon: IconName };

/** Groups in the order the filter lists them: the work first, then the fleet, then the hub. */
export const GROUPS: readonly Group[] = [
  { key: "execution", label: "Actions", one: "Action", icon: "approval" },
  { key: "operation", label: "Operations", one: "Operation", icon: "operations" },
  { key: "incident", label: "Incidents", one: "Incident", icon: "incidents" },
  { key: "policy", label: "Policy", one: "Policy", icon: "policy" },
  { key: "autonomy", label: "Acting on its own", one: "Autonomy", icon: "play" },
  { key: "containment", label: "Containment", one: "Containment", icon: "shield" },
  { key: "package", label: "Packages", one: "Package", icon: "packages" },
  { key: "host", label: "Hosts", one: "Host", icon: "hosts" },
  { key: "agent", label: "Agents", one: "Agent", icon: "plug" },
  { key: "skill", label: "Skills", one: "Skill", icon: "plan" },
  { key: "helper", label: "Helper keys", one: "Helper", icon: "key" },
  { key: "knowledge", label: "Knowledge", one: "Knowledge", icon: "knowledge" },
  { key: "note", label: "Notes", one: "Note", icon: "note" },
  { key: "ack_rule", label: "Known conditions", one: "Known condition", icon: "shield" },
  { key: "first_scan", label: "First scan", one: "First scan", icon: "search" },
  { key: "settings", label: "Settings", one: "Settings", icon: "settings" },
  { key: "auth", label: "Sign-in", one: "Sign-in", icon: "lock" },
  { key: "hub", label: "Password", one: "Hub", icon: "key" },
  { key: "backup", label: "Backups", one: "Backup", icon: "archive" },
  { key: "chat", label: "Chat", one: "Chat", icon: "send" },
  { key: "conversation", label: "Conversations", one: "Conversation", icon: "operatorNav" },
  { key: "audit", label: "Audit log", one: "Audit log", icon: "audit" },
];

/** The group a kind belongs to, or a neutral one for a group this page does not know. */
export function groupOf(kind: string): Group {
  const key = kind.split(".")[0] ?? kind;
  return GROUPS.find((g) => g.key === key) ?? { key, label: key, one: key, icon: "audit" };
}

const RED =
  /(^|_)(failed|refused|outcome_unknown|broken|mismatch|regressed|lost|rejected|untrusted|blocked|revoked)($|_)|key_untrusted_detected/;
const OCHRE = /(^|_)(expired|paused|not_run|unavailable|stale|rolled_back|withheld)($|_)/;
const SAGE =
  /(^|_)(succeeded|installed|uninstalled|confirmed|verified|applied|enrolled|published|accepted|restored|resolved|resumed|setup|created_ok)($|_)/;
const BLUE =
  /(^|_)(proposed|approved|requested|dispatched|relayed|applying|confirming|answered)($|_)/;

/** The tone of an entry, from its verb. */
export function toneOf(kind: string): Tone {
  if (kind === "backup.created") return "sage";
  if (kind === "auth.login_failed" || kind === "audit.chain_broken") return "red";
  const verb = kind.slice(kind.lastIndexOf(".") + 1);
  if (RED.test(verb)) return "red";
  if (OCHRE.test(verb)) return "ochre";
  if (SAGE.test(verb)) return "sage";
  if (BLUE.test(verb)) return "blue";
  return "soft";
}

/** Who did it: you, you through a chat platform, or Domovoi (and which part of it). */
export function whoOf(actor: string): { name: string; part: string | null; icon: IconName } {
  if (actor.startsWith("user:")) return { name: "You", part: null, icon: "personCheck" };
  if (actor.startsWith("chat:")) {
    const platform = actor.split(":")[1] ?? "chat";
    return { name: "You", part: `in ${capital(platform)}`, icon: "send" };
  }
  const part = actor.split(":").slice(1).join(":") || actor;
  return { name: "Domovoi", part: part.replace(/[_-]/g, " "), icon: "operatorNav" };
}

function capital(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** The entry's detail as an object; anything else (cut short, a bare value) as empty. */
export function parseDetail(detail: string): Detail {
  try {
    const value: unknown = JSON.parse(detail);
    return value && typeof value === "object" && !Array.isArray(value) ? (value as Detail) : {};
  } catch {
    return {};
  }
}

/** A string field of the detail, or null. */
export function str(d: Detail, key: string): string | null {
  const v = d[key];
  return typeof v === "string" && v ? v : null;
}

const q = (v: string | null) => (v ? ` “${v}”` : "");
const on = (v: string | null) => (v ? ` ${v}` : "");

type Say = (d: Detail) => string;

const KNOWN: Record<string, Say> = {
  "auth.setup": (d) => `Created the account${q(str(d, "username"))}`,
  "auth.login": () => "Signed in",
  "auth.login_failed": () => "A sign-in failed",
  "auth.logout": () => "Signed out",
  "hub.password_set": () => "Changed the password",
  "settings.changed": () => "Changed the settings",
  "settings.rolled_back": () => "Settings rolled back after a failed start",
  "settings.host_checks": () => "Changed a host's checks",
  "settings.host_docker": () => "Changed a host's Docker settings",
  "host.invite_created": () => "Made an invite to add a host",
  "host.agent_revoked": () => "Revoked a host's agent",
  "host.icon_set": () => "Changed a host's icon",
  "agent.enrolled": () => "A new agent joined",
  "agent.protocol_reported": () => "An agent reported its version",
  "skill.enabled": (d) => `Turned on skills${on(str(d, "skill"))}`,
  "skill.disabled": (d) => `Turned off skills${on(str(d, "skill"))}`,
  "incident.acked": () => "Acknowledged an incident",
  "incident.muted": () => "Muted an incident",
  "incident.unmuted": () => "Unmuted an incident",
  "incident.dismissed": (d) =>
    `Dismissed an incident${str(d, "reason") ? `: ${str(d, "reason")}` : ""}`,
  "operation.created": () => "Started an operation",
  "operation.cancelled": () => "Cancelled an operation",
  "operation.paused": () => "Paused an operation",
  "operation.resumed": () => "Resumed an operation",
  "operation.answered": () => "Answered an operation's question",
  "operation.summary_edited": (d) =>
    `Corrected what an operation found${on(str(d, "field") && `(${str(d, "field")})`)}`,
  "execution.proposed": (d) => `Proposed${on(str(d, "contract")) || " an action"}`,
  "execution.approved": (d) => `Approved${on(str(d, "contract")) || " an action"}`,
  "execution.denied": (d) => `Turned down${on(str(d, "contract")) || " an action"}`,
  "execution.expired": () => "An approval window closed with no decision",
  "execution.dispatched": (d) => `Sent${on(str(d, "contract")) || " an action"} to the agent`,
  "execution.succeeded": (d) => `${str(d, "contract") ?? "An action"} ran and worked`,
  "execution.failed": (d) => `${str(d, "contract") ?? "An action"} ran and failed`,
  "execution.outcome_unknown": () => "An action may have run; nobody knows",
  "execution.unavailable": () => "An action could not run on that host",
  "execution.token_rotated": () => "Renewed a chat approval link",
  "execution.unknown_resolved": () => "Recorded what happened after checking the host",
  "policy.draft_saved": () => "Saved the policy draft",
  "policy.draft_discarded": () => "Threw away the policy draft",
  "policy.published": (d) =>
    `Published policy${typeof d.number === "number" ? ` version ${d.number}` : ""}`,
  "policy.lock_changed": (d) => `Changed a locked rule${on(str(d, "rule"))}`,
  "policy.permit_issued": () => "A rule let an action run on its own",
  "policy.permit_withheld": () => "Held back an action a rule would have allowed",
  "policy.rule_reset": (d) => `Reset a rule on hold${on(str(d, "rule"))}`,
  "autonomy.paused": (d) =>
    `Paused acting on its own${str(d, "reason") ? `: “${str(d, "reason")}”` : ""}`,
  "autonomy.resumed": () => "Let Domovoi act on its own again",
  "package.imported": (d) => `Added${on(str(d, "package")) || " a package"} to the store`,
  "package.deleted": (d) => `Removed${on(str(d, "package")) || " a package"} from the store`,
  "package.install_requested": (d) => `Asked to install${on(str(d, "package")) || " a package"}`,
  "package.uninstall_requested": (d) =>
    `Asked to uninstall${on(str(d, "package")) || " a package"}`,
  "package.installed": (d) => `Installed${on(str(d, "package")) || " a package"}`,
  "package.uninstalled": (d) => `Uninstalled${on(str(d, "package")) || " a package"}`,
  "package.enabled": (d) => `Turned on${on(str(d, "package")) || " a package"}'s skills`,
  "package.disabled": (d) => `Turned off${on(str(d, "package")) || " a package"}'s skills`,
  "package.install_dispatched": (d) => `Sent${on(str(d, "package")) || " a package"} to install`,
  "package.relayed": (d) => `Copied${on(str(d, "package")) || " a package"} to the host`,
  "package.rejected": (d) =>
    `The host refused${on(str(d, "package")) || " a package"}${str(d, "code") ? ` (${str(d, "code")?.replace(/_/g, " ")})` : ""}`,
  "package.not_run": (d) =>
    `${str(d, "package") ?? "A package"} was not installed${str(d, "code") ? ` (${str(d, "code")?.replace(/_/g, " ")})` : ""}`,
  "package.cancelled": (d) => `Cancelled installing${on(str(d, "package")) || " a package"}`,
  "package.outcome_unknown": () => "A package change may have happened; nobody knows",
  "package.install_confirmed_by_journal": () => "The agent's journal confirmed an install",
  "package.inventory_refreshed": () => "Read what is installed on a host",
  "package.enable_refused": () => "Refused to turn on a package's skills",
  "package.key_untrusted_detected": () => "Found a package signed by an untrusted key",
  "containment.requested": () => "Asked to block a source",
  "containment.applied": () => "Blocked a source",
  "containment.confirmed": () => "Confirmed a block holds",
  "containment.released": () => "Lifted a block",
  "containment.expired": () => "A block ran out",
  "containment.refused": () => "A block was refused",
  "helper.key_pinned": () => "Trusted a host's helper key",
  "helper.key_unpinned": () => "Stopped trusting a host's helper key",
  "helper.key_rotated": () => "A host's helper key changed, as expected",
  "helper.key_mismatch": () => "A host's helper key did not match",
  "knowledge.fact.asserted": (d) =>
    `Recorded a fact${on(str(d, "predicate") && `(${str(d, "predicate")})`)}`,
  "knowledge.fact.accepted": () => "Kept a proposed fact",
  "knowledge.fact.verified": () => "Confirmed a fact still holds",
  "knowledge.fact.retracted": () => "Withdrew a fact",
  "knowledge.relation.asserted": () => "Recorded how two things relate",
  "knowledge.relation.retracted": () => "Withdrew a relation",
  "knowledge.entity.created": () => "Named a new thing",
  "note.created": (d) => `Wrote a note${q(str(d, "title"))}`,
  "note.updated": (d) => `Edited a note${q(str(d, "title"))}`,
  "note.deleted": (d) => `Deleted a note${q(str(d, "title"))}`,
  "ack_rule.matched": () => "A known condition explained new signals",
  "ack_rule.created": () => "Added a known condition",
  "conversation.deleted": () => "Deleted an Operator chat",
  "backup.created": () => "Wrote the nightly backup",
  "backup.failed": () => "The nightly backup failed",
  "backup.restored": () => "Restored from a backup",
  "audit.chain_broken": () => "Found the audit log changed outside Domovoi",
};

/** The entry in one plain sentence. */
export function sentence(row: Row, d: Detail = parseDetail(row.detail)): string {
  const known = KNOWN[row.kind];
  if (known) return known(d);
  const verb = row.kind.slice(row.kind.indexOf(".") + 1).replace(/[._]/g, " ");
  return `${groupOf(row.kind).one}: ${verb}`;
}
