/**
 * The unsaved changes as the review lists them: the field's name and section, what it was and
 * what it becomes in words (a secret only as set, replaced or cleared), and why it needs the
 * password, if it does.
 */
import { GROUPS } from "./groups";
import { defaultAt, isSecretOp, stepUpWhy, type Draft, type Drafts, type Json } from "./model";
import type { GroupSpec } from "./spec";

/** One line of the review. */
export type ReviewRow = {
  path: string;
  label: string;
  section: string;
  was: string;
  becomes: string;
  stepUp: string | null;
};

const FIELDS = new Map(
  GROUPS.flatMap((g) =>
    g.sections.flatMap((s) => s.fields.map((f) => [f.path, { f, s }] as const)),
  ),
);

/** Which group a path belongs to (by its section's fields, or by its extra). */
export function groupOf(path: string): GroupSpec | undefined {
  const head = path.split(".")[0];
  return GROUPS.find((g) =>
    g.sections.some(
      (s) =>
        s.fields.some((f) => f.path === path) ||
        (s.extra === "webhooks" && head === "webhooks") ||
        (s.extra === "notifiers" && head === "notifiers") ||
        (s.extra === "probes" && head === "probes") ||
        (s.extra === "retention" && head === "retention") ||
        (s.extra?.startsWith("test-llm") && path.startsWith(`llm.${s.extra.slice(9)}.`)),
    ),
  );
}

function words(value: Json | undefined, fallback: Json): string {
  const v = value ?? null;
  if (v === null) return fallback === null ? "not set" : `default (${words(fallback, null)})`;
  if (typeof v === "boolean") return v ? "on" : "off";
  if (Array.isArray(v)) return v.length ? v.join(", ") : "none";
  if (typeof v === "object") return "set";
  return String(v);
}

function becomes(draft: Draft, fallback: Json): string {
  if (isSecretOp(draft)) return "set" in draft ? "a new value" : "cleared";
  return words(draft as Json, fallback);
}

/** "Matrix" or "Webhook", from a notifier as drafted or as saved. */
function notifierKind(draft: Json | undefined, saved: Json | undefined): string {
  const kind = [draft, saved].map((n) => (n as { kind?: string } | null | undefined)?.kind);
  return kind.includes("matrix") ? "Matrix" : "Webhook";
}

/** The review rows for `drafts`, given the saved value of each path. */
export function reviewRows(
  drafts: Drafts,
  saved: (path: string) => Json | undefined,
  schema: unknown,
): ReviewRow[] {
  return Object.entries(drafts).map(([path, draft]) => {
    const known = FIELDS.get(path);
    const fallback = defaultAt(schema, path);
    const head = path.split(".");
    let label = known?.f.label ?? path;
    let section = known?.s.title ?? groupOf(path)?.title ?? "";
    let was =
      known?.f.kind === "secret" ? (saved(path) ? "set" : "not set") : words(saved(path), fallback);
    let next = becomes(draft, fallback);
    if (head[0] === "webhooks") {
      label = `Webhook ${head[1]}`;
      section = "Webhooks";
      was = saved(path) ? "exists" : "none";
      next = draft === null ? "removed" : "added";
    } else if (head[0] === "notifiers" && head.length === 2) {
      label = `${notifierKind(draft, saved(path))} ${head[1]}`;
      section = "Webhooks and Matrix";
      was = saved(path) ? "exists" : "none";
      next = draft === null ? "removed" : "added";
    } else if (head[0] === "notifiers" && head[2] === "enabled") {
      label = `${notifierKind(undefined, saved(`notifiers.${head[1]}`))} ${head[1]}`;
      section = "Webhooks and Matrix";
      was = saved(path) === false ? "off" : "on";
      next = draft ? "on" : "off";
    } else if (head[0] === "probes") {
      label = "Probes";
      section = "Probes";
      const count = (v: unknown) => (Array.isArray(v) ? v.length : 0);
      was = `${count(saved(path))} probes`;
      next = `${count(draft)} probes`;
    }
    return { path, label, section, was, becomes: next, stepUp: stepUpWhy(path, draft) };
  });
}
