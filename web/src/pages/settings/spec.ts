/**
 * What the settings page edits: groups in the left list, each holding sections of fields. A
 * field names its `hub.toml` path; its default and long description come from the hub's schema,
 * so only the words a person reads first live here.
 */
import type { IconName } from "../../ui/icons";

/** How a field is edited. */
export type FieldKind =
  "text" | "number" | "bool" | "duration" | "time" | "url" | "secret" | "list" | "ids" | "select";

/** One setting. */
export type FieldSpec = {
  path: string;
  label: string;
  kind: FieldKind;
  /** One plain line under the field; the schema's description is used when absent. */
  help?: string;
  placeholder?: string;
  unit?: string;
  /** For a number stored in small units: the page shows the value divided by this and saves
   * what is typed multiplied by it (bytes shown as MiB, millionths of a dollar as dollars). */
  scale?: number;
  options?: ReadonlyArray<{ value: string; label: string }>;
  /** Takes the whole row (lists, URLs). */
  wide?: boolean;
};

/** Something a section offers besides its fields. */
export type SectionExtra =
  | "test-discord"
  | "test-discord-webhook"
  | "test-telegram"
  | "test-heartbeat"
  | "test-llm-primary"
  | "test-llm-secondary"
  | "digest"
  | "webhooks"
  | "notifiers"
  | "probes"
  | "usage"
  | "retention"
  | "backups"
  | "updates";

/** A heading and its fields. */
export type SectionSpec = {
  id: string;
  title: string;
  /** One line under the heading. */
  intro?: string;
  fields: FieldSpec[];
  extra?: SectionExtra;
  /**
   * The path of the on/off field that switches the whole section. It is drawn in the heading,
   * and the rest of the section folds away while it is off.
   */
  toggle?: string;
  /**
   * The section's fields are limits or budgets: they stay in view, dimmed and still editable,
   * while the switch is off, so a person can set them before turning the feature on.
   */
  keepLimitsVisible?: boolean;
  /** What "off" means, in one line, shown while the section is switched off. */
  offNote?: string;
  /** Fields that must have a value before the switched-on section can work. */
  needs?: string[];
  /** Keeps what the section offers besides its fields visible while it is off. */
  extraWhenOff?: boolean;
};

/** One entry in the left list. */
export type GroupSpec = {
  id: string;
  title: string;
  icon: IconName;
  /** What is in it, for the list's second line. */
  blurb: string;
  sections: SectionSpec[];
};

export const PROVIDERS = [
  { value: "anthropic", label: "Anthropic" },
  { value: "openai_compatible", label: "OpenAI-compatible" },
  { value: "cli", label: "Local CLI (Claude Code, Codex)" },
] as const;

const PRESETS = [
  { value: "claude", label: "Claude Code" },
  { value: "codex", label: "Codex" },
] as const;

/** The fields of one model provider slot. */
export function providerFields(slot: "llm.primary" | "llm.secondary"): FieldSpec[] {
  return [
    { path: `${slot}.kind`, label: "Provider", kind: "select", options: PROVIDERS },
    { path: `${slot}.model`, label: "Model", kind: "text", placeholder: "claude-sonnet-5-5" },
    { path: `${slot}.base_url`, label: "Base URL", kind: "url", wide: true },
    { path: `${slot}.api_key`, label: "API key", kind: "secret" },
    {
      path: `${slot}.timeout`,
      label: "Silent for at most",
      kind: "duration",
      help: "How long one call may go without sending anything before it is given up. Default 2m.",
    },
    {
      path: `${slot}.call_deadline`,
      label: "One call at most",
      kind: "duration",
      help: "The longest one call may take, even while it keeps streaming. Default 5m. A triage run as a whole stops at Seconds per run.",
    },
    { path: `${slot}.cli.preset`, label: "CLI", kind: "select", options: PRESETS },
    { path: `${slot}.cli.command`, label: "Program (absolute path)", kind: "text", wide: true },
    {
      path: `${slot}.cli.args`,
      label: "Arguments",
      kind: "list",
      wide: true,
      help: "Replace the CLI's own arguments when set. Check them against its --help.",
    },
    { path: `${slot}.fallback_models`, label: "Fallback models", kind: "list", wide: true },
    {
      path: `${slot}.price.input_per_mtok_usd`,
      label: "Backup price, input",
      kind: "number",
      unit: "$ / M tokens",
      help: "Used only when the call reports no cost and no price list knows the model.",
    },
    {
      path: `${slot}.price.output_per_mtok_usd`,
      label: "Backup price, output",
      kind: "number",
      unit: "$ / M tokens",
    },
    {
      path: `${slot}.price.cache_read_per_mtok_usd`,
      label: "Backup price, cache read",
      kind: "number",
      unit: "$ / M tokens",
      help: "Prompt tokens read from the provider's cache. Empty means the input price.",
    },
    {
      path: `${slot}.price.cache_write_per_mtok_usd`,
      label: "Backup price, cache write",
      kind: "number",
      unit: "$ / M tokens",
      help: "Prompt tokens written to the provider's cache. Empty means the input price.",
    },
  ];
}

/** Which provider fields apply to a provider kind (the rest are hidden, not cleared). */
export function providerShows(kind: string, path: string): boolean {
  const key = path.split(".").slice(2).join(".");
  if (key === "kind" || key === "timeout" || key.startsWith("price.")) return true;
  if (key === "call_deadline") return true;
  if (kind === "cli") return key.startsWith("cli.");
  if (key.startsWith("cli.")) return false;
  return true;
}
