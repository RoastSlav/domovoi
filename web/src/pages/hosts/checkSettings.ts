/**
 * A check's settings as they apply: the catalogue's defaults, then what the agent reports, then
 * the person's override. Also the settings in plain words, the problems with an edit, and how a
 * reading sits against its warning and critical levels.
 */
import type { Schemas } from "../../api/client";
import type { Tone } from "../../ui/Stitch";
import { duration } from "../operations/OperationHeader";
import type { CheckInfo, NumberSetting, Scale } from "./checkCatalog";

type Check = Schemas["HostCheckDto"];

/** Threshold values by key. */
export type Values = Record<string, unknown>;

/** The agent's values: the catalogue's defaults with what the agent reports on top. */
export function agentValues(info: CheckInfo, check: Check | undefined): Values {
  const base: Values = {};
  for (const s of info.settings) {
    if (s.kind === "number" && s.fallback !== null) base[s.key] = s.fallback;
  }
  return { ...base, ...((check?.reported?.thresholds ?? {}) as Values) };
}

/** What applies now: the agent's values with the override on top. */
export function effective(info: CheckInfo, check: Check | undefined) {
  const over = check?.overrides;
  return {
    enabled: over?.enabled ?? check?.reported?.enabled ?? true,
    interval: over?.interval_seconds ?? check?.reported?.interval_seconds ?? null,
    values: { ...agentValues(info, check), ...((over?.thresholds ?? {}) as Values) },
  };
}

/** A number for people: no trailing zeros, thousands kept short. */
export function num(n: number): string {
  return Number.isInteger(n) ? String(n) : String(Number(n.toFixed(2)));
}

function n(values: Values, key: string): number | null {
  const v = values[key];
  return typeof v === "number" ? v : null;
}

function list(values: Values, key: string): string[] {
  const v = values[key];
  return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
}

/** The levels of a check in one short sentence, or null when it has none. */
export function levelsSentence(info: CheckInfo, values: Values): string | null {
  switch (info.key) {
    case "disk.free": {
      const w = n(values, "warning_free_pct");
      const c = n(values, "critical_free_pct");
      const floor = n(values, "floor_free_gib");
      const mounts = Object.keys((values.mounts as object | undefined) ?? {}).length;
      const parts = [`Warns below ${num(w ?? 15)} % free, critical below ${num(c ?? 6)} %`];
      if (floor) parts.push(`quiet with ${num(floor)} GiB free`);
      if (mounts) parts.push(`${mounts} disk${mounts > 1 ? "s" : ""} with own levels`);
      const skip = list(values, "ignore").length;
      if (skip) parts.push(`skips ${skip}`);
      return parts.join(" · ");
    }
    case "memory.available": {
      const c = n(values, "critical_available_gib");
      return [
        `Warns below ${num(n(values, "warning_available_gib") ?? 1.5)} GiB available`,
        c !== null ? `critical below ${num(c)} GiB` : null,
        `swap over ${num(n(values, "warning_swap_used_pct") ?? 50)} %`,
      ]
        .filter(Boolean)
        .join(" · ");
    }
    case "temperature.cpu":
      return `Warns at ${num(n(values, "warning_c") ?? 88)} °C, critical at ${num(n(values, "critical_c") ?? 95)} °C`;
    case "power.supply": {
      const limit = n(values, "charge_limit_pct");
      return [
        `Critical below ${num(n(values, "low_battery_pct") ?? 30)} % on battery`,
        limit !== null ? `charge limit ${num(limit)} %` : null,
      ]
        .filter(Boolean)
        .join(" · ");
    }
    case "unit.watch": {
      const units = list(values, "units");
      return units.length
        ? `Watches ${units.join(", ")}`
        : "No services listed, so it watches nothing";
    }
    case "security.fail2ban": {
      const jails = list(values, "jails");
      return jails.length
        ? `Reads ${jails.join(", ")} · notes over ${num(n(values, "bans_per_hour") ?? 20)} bans an hour`
        : "No jails listed, so it reads nothing";
    }
    case "container.restart_loop":
      return `Warns at ${num(n(values, "restarts") ?? 3)} restarts within an hour`;
    default:
      return null;
  }
}

/** How often, in words: "every 5 min". */
export function everyWords(seconds: number | null): string {
  return seconds ? `every ${duration(seconds)}` : "at its own pace";
}

/** What is wrong with the edited values, by setting key. */
export function problems(info: CheckInfo, values: Values): Record<string, string> {
  const out: Record<string, string> = {};
  for (const s of info.settings) {
    const v = values[s.key];
    if (s.kind !== "number" || v === undefined || v === null) continue;
    if (typeof v !== "number" || !Number.isFinite(v)) out[s.key] = "Enter a number.";
    else if (s.whole && !Number.isInteger(v)) out[s.key] = "Use a whole number.";
    else if (v < s.min || v > s.max) out[s.key] = `Use ${num(s.min)} to ${num(s.max)}.`;
  }
  for (const s of info.settings) {
    if (!s.key.startsWith("warning_")) continue;
    const rest = s.key.slice("warning_".length);
    const w = n(values, s.key);
    const c = n(values, `critical_${rest}`);
    if (w === null || c === null || out[`critical_${rest}`]) continue;
    const falls = rest.includes("free") || rest.includes("available");
    if (falls ? c > w : c < w) {
      out[`critical_${rest}`] = falls
        ? "The critical level must be at or below the warning level."
        : "The critical level must be at or above the warning level.";
    }
  }
  return out;
}

/** The tone of a reading against a scale's levels. */
export function readingTone(value: number, scale: Scale, values: Values): Tone {
  const w = n(values, scale.warning);
  const c = scale.critical ? n(values, scale.critical) : null;
  const past = (level: number | null) =>
    level !== null && (scale.falls ? value <= level : value >= level);
  // A scale with one level (the battery) marks that level as critical.
  if (past(c) || (!scale.critical && past(w))) return "red";
  if (past(w)) return "ochre";
  return "sage";
}

/** The number setting with `key`, if the check has one. */
export function numberSetting(info: CheckInfo, key: string): NumberSetting | undefined {
  const s = info.settings.find((x) => x.key === key);
  return s?.kind === "number" ? s : undefined;
}
