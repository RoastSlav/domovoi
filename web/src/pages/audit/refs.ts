/**
 * What an audit entry is about: the host it touched (by id, from its subject or detail) and the
 * page where the thing itself lives, so the About column can link there.
 */
import { str, type Detail, type Row } from "./words";

/** A link to the thing an entry is about. */
export type Ref = { label: string; to: string };

function idOf(subject: string, prefix: string): string | null {
  return subject.startsWith(`${prefix}:`) ? subject.slice(prefix.length + 1) || null : null;
}

/** The host an entry touched, by id, or null. */
export function hostIdOf(row: Row, d: Detail): string | null {
  return (
    idOf(row.subject, "host") ?? str(d, "host") ?? idOf(str(d, "subject") ?? "", "host") ?? null
  );
}

/** Where the thing an entry is about lives, or null when it has no page. */
export function refOf(row: Row, d: Detail): Ref | null {
  const s = row.subject;
  const operation = idOf(s, "operation") ?? str(d, "operation");
  if (operation) return { label: "Operation", to: `/operations/${operation}` };
  const incident = idOf(s, "incident");
  if (incident) return { label: "Incident", to: `/incidents/${incident}` };
  const pkg = str(d, "package");
  if (row.kind.startsWith("package.") && pkg) {
    const version = str(d, "version");
    return version
      ? { label: pkg, to: `/packages/${pkg}/${version}` }
      : { label: pkg, to: `/packages?q=${encodeURIComponent(pkg)}` };
  }
  const job = idOf(s, "install_job") ?? str(d, "job");
  if (job) return { label: "Install job", to: `/packages/jobs/${job}` };
  const note = idOf(s, "note");
  if (note && row.kind !== "note.deleted") return { label: "Note", to: `/knowledge/notes/${note}` };
  if (row.kind.startsWith("policy.")) return { label: "Policy history", to: "/policy?tab=history" };
  if (row.kind.startsWith("autonomy.")) return { label: "Policy", to: "/policy" };
  if (row.kind.startsWith("knowledge.")) return { label: "Knowledge", to: "/knowledge" };
  return null;
}

/** The subject shortened ("policy 01a23946") for the About column when nothing else names it. */
export function shortSubject(subject: string): string {
  const [kind, ...rest] = subject.split(":");
  const id = rest.join(":");
  if (!id) return subject;
  return /^[0-9a-f-]{20,}$/i.test(id) ? `${kind} ${id.slice(0, 8)}` : `${kind} ${id}`;
}
