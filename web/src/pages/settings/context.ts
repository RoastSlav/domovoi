/**
 * What every section of the settings page reads: the saved settings, the schema, the unsaved
 * changes and the problems the hub reported, with the two ways to change a field.
 */
import { createContext, useContext } from "react";
import type { FieldState } from "./Field";
import {
  defaultAt,
  describe,
  originOf,
  valueAt,
  type Draft,
  type Drafts,
  type Json,
} from "./model";
import type { Editable, SettingsDto } from "./queries";
import type { FieldSpec } from "./spec";

/** The page's settings state. */
export type SettingsState = {
  summary: SettingsDto;
  editable: Editable;
  schema: unknown;
  drafts: Drafts;
  /** Problems by path: the hub's own issues and those a refused save named. */
  problems: Readonly<Record<string, string>>;
  set: (path: string, next: Draft) => void;
  undo: (path: string) => void;
};

export const SettingsContext = createContext<SettingsState | null>(null);

/** The settings state; only used inside the page. */
export function useSettingsState(): SettingsState {
  const state = useContext(SettingsContext);
  if (!state) throw new Error("settings state used outside the settings page");
  return state;
}

/**
 * The saved value of `path`. Chat ids are read from the summary, where they are strings:
 * JavaScript numbers cannot hold a 64-bit id exactly.
 */
export function savedAt(
  state: Pick<SettingsState, "summary" | "editable">,
  path: string,
): Json | undefined {
  const discord = state.summary.discord;
  if (path === "discord.allowed_user_ids" && discord) return discord.allowed_user_ids;
  if (path === "discord.channel_id" && discord) return String(discord.channel_id);
  const telegram = state.summary.telegram;
  if (path === "telegram.allowed_user_ids" && telegram) return telegram.allowed_user_ids;
  return valueAt(state.editable.values, path);
}

/**
 * What a change is compared with to tell whether it changes anything: the saved value, or for an
 * on/off setting never saved, the default it already has. Switching one on and off again is then
 * no change at all.
 */
export function baseline(
  state: Pick<SettingsState, "summary" | "editable">,
  schema: unknown,
  path: string,
  next: Draft,
): Json | undefined {
  const saved = savedAt(state, path);
  if (saved !== undefined || typeof next !== "boolean") return saved;
  if (path === "discord.enabled" && !state.summary.discord) return false;
  return defaultAt(schema, path);
}

/** The value a field shows now: the unsaved change if there is one, else the saved value. */
export function currentAt(state: SettingsState, path: string): Json | undefined {
  const draft = state.drafts[path];
  if (draft !== undefined && (draft === null || typeof draft !== "object" || Array.isArray(draft)))
    return draft as Json;
  return savedAt(state, path) ?? defaultAt(state.schema, path);
}

/** Everything one field needs. */
export function fieldState(state: SettingsState, spec: FieldSpec): FieldState {
  // Discord's own default is "on", but with no Discord section nothing runs: it reads off.
  const discordOff = spec.path === "discord.enabled" && !state.summary.discord;
  return {
    spec,
    saved: savedAt(state, spec.path),
    draft: state.drafts[spec.path],
    fallback: discordOff ? false : defaultAt(state.schema, spec.path),
    description: discordOff
      ? "Whether the bot runs. Off until a bot token and channel are set."
      : describe(state.schema, spec.path),
    origin: originOf(state.editable.fields, spec.path),
    problem: state.problems[spec.path],
  };
}
