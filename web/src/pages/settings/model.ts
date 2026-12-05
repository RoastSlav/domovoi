/**
 * The settings as data: reading a path out of the `hub.toml`-shaped values, a field's default
 * and description from the hub's JSON Schema, where a value comes from, the unsaved changes and
 * the patch they make. Pure functions, so the page and its tests share them.
 */

/** A JSON value as the hub sends it. */
export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

/** An unsaved change: a new value, `null` to go back to the default, or a secret operation. */
export type Draft = Json | { set: string } | { clear: true };

/** Every unsaved change, by path. */
export type Drafts = Readonly<Record<string, Draft>>;

/** The value at `path` (`a.b.c`), or undefined when nothing sets it. */
export function valueAt(values: unknown, path: string): Json | undefined {
  let at: unknown = values;
  for (const key of path.split(".")) {
    if (at === null || typeof at !== "object" || Array.isArray(at)) return undefined;
    at = (at as Record<string, unknown>)[key];
  }
  return at as Json | undefined;
}

type Schema = {
  $ref?: string;
  $defs?: Record<string, Schema>;
  properties?: Record<string, Schema>;
  anyOf?: Schema[];
  oneOf?: Schema[];
  allOf?: Schema[];
  default?: Json;
  description?: string;
};

function resolve(root: Schema, node: Schema | undefined): Schema | undefined {
  let at = node;
  for (let i = 0; at?.$ref && i < 8; i++) {
    const name = at.$ref.split("/").pop() ?? "";
    at = root.$defs?.[name];
  }
  return at;
}

/** The schema node for `path`, following references and optional wrappers. */
export function schemaAt(schema: unknown, path: string): Schema | undefined {
  const root = schema as Schema;
  let at: Schema | undefined = root;
  for (const key of path.split(".")) {
    at = resolve(root, at);
    if (!at) return undefined;
    const props: Schema | undefined =
      at.properties?.[key] ??
      [...(at.anyOf ?? []), ...(at.oneOf ?? []), ...(at.allOf ?? [])]
        .map((s) => resolve(root, s)?.properties?.[key])
        .find(Boolean);
    at = props;
  }
  return at;
}

/** The documented default, as the schema states it (`null` when there is none). */
export function defaultAt(schema: unknown, path: string): Json {
  return schemaAt(schema, path)?.default ?? null;
}

/** The schema's description with Markdown code marks taken out. */
export function describe(schema: unknown, path: string): string | undefined {
  return schemaAt(schema, path)?.description?.replace(/`/g, "");
}

/**
 * Where a field's value comes from: `ui`, `file`, `env:VAR`, or `default`. An entry for an
 * array or a secret covers everything under it.
 */
export function originOf(fields: Readonly<Record<string, string>>, path: string): string {
  const parts = path.split(".");
  for (let n = parts.length; n > 0; n--) {
    const found = fields[parts.slice(0, n).join(".")];
    if (found) return found;
  }
  return "default";
}

/** Whether a field is set outside the UI (`hub.toml` or the environment) and so read-only. */
export function lockedBy(origin: string): "file" | "env" | null {
  if (origin === "file") return "file";
  if (origin.startsWith("env:")) return "env";
  return null;
}

/** Whether two values are the same, for dropping a change that undoes itself. */
export function same(a: unknown, b: unknown): boolean {
  return JSON.stringify(a ?? null) === JSON.stringify(b ?? null);
}

/** Whether `draft` is a secret operation. */
export function isSecretOp(draft: Draft): draft is { set: string } | { clear: true } {
  return (
    draft !== null &&
    typeof draft === "object" &&
    !Array.isArray(draft) &&
    ("set" in draft || "clear" in draft)
  );
}

/** Sets or drops one change: a value equal to the saved one is no change at all. */
export function withDraft(
  drafts: Drafts,
  path: string,
  next: Draft,
  saved: Json | undefined,
): Drafts {
  const rest = { ...drafts };
  delete rest[path];
  if (!isSecretOp(next) && same(next, saved ?? null)) return rest;
  return { ...rest, [path]: next };
}

/** The changes under any of `paths`' sections, for one group's save. */
export function draftsFor(drafts: Drafts, paths: ReadonlySet<string>): Drafts {
  return Object.fromEntries(Object.entries(drafts).filter(([p]) => paths.has(p)));
}

/** The `changes` body of a save: nested like `hub.toml`, `null` unsets, secrets as operations. */
export function patchOf(drafts: Drafts): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const [path, value] of Object.entries(drafts)) {
    const keys = path.split(".");
    let at = out;
    for (const key of keys.slice(0, -1)) {
      const next = at[key];
      at = (next && typeof next === "object" ? next : (at[key] = {})) as Record<string, unknown>;
    }
    at[keys[keys.length - 1] ?? path] = value;
  }
  return out;
}

/** Paths the hub asks the password for (mirrors `settings/step_up.rs`), and why. */
const STEP_UP: ReadonlyArray<[RegExp, string]> = [
  [/^(discord|telegram)\.allowed_user_ids$/, "widens who can approve actions from chat"],
  [/^web\.trusted_proxies$/, "changes which client addresses the hub trusts"],
  [/^webhooks(\.|$)/, "webhooks decide who can raise incidents"],
  [/^notifiers(\.|$)/, "it changes where incidents are sent"],
  [/^llm\.[^.]+\.cli(\.|$)/, "the program the hub runs as the model"],
  [/^metrics(\.|$)/, "who can read the hub's metrics"],
  [/^retention(\.|$)/, "how long data is kept"],
  [/^backup\.keep(_pre_migrate)?$/, "fewer backups can remove recovery points"],
  [
    /^policy\.(permit_ttl|circuit_failures|circuit_window|max_permits_per_hour)$/,
    "how much runs unattended",
  ],
  [/^packages(\.|$)/, "packages can put code on hosts"],
];

/** The default a description states in words ("Default `10s`.", "such as `"09:00"`"). */
export function statedDefault(description: string | undefined): string | null {
  if (!description) return null;
  const found = /\b(?:Default|such as)\s+"?([^\s",;]+?)"?(?:[.,;]\s|[.,;]?$)/.exec(description);
  return found?.[1] ?? null;
}

/** A description cut to its first sentence, with its default sentence when that comes later. */
export function shortHelp(description: string | undefined): string | undefined {
  if (!description) return undefined;
  const sentences = description.match(/[^.]+(?:\.(?=\s|$)|$)/g)?.map((s) => s.trim()) ?? [];
  const first = sentences[0] ?? description;
  const stated = sentences.slice(1).find((s) => /^Default\b/.test(s));
  return stated ? `${first} ${stated}` : first;
}

/** Why a change needs the password, or null when it does not. */
export function stepUpWhy(path: string, draft: Draft): string | null {
  if (isSecretOp(draft)) return "it stores or clears a secret";
  return STEP_UP.find(([rule]) => rule.test(path))?.[1] ?? null;
}
