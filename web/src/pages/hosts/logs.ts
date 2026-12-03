/**
 * Reading agent log lines: the message split from its `key=value` fields, a short name for the
 * module that logged it, filtering by text and module, and the plain-text form for download.
 */
import type { Schemas } from "../../api/client";

/** A log line as the hub sends it. */
export type Line = Schemas["LogLineDto"];

/** One `key=value` field of a message. */
export type Field = { key: string; value: string };

const KEY = /(?:^|\s)([a-z_][a-z0-9_.]*)=/g;

/** "agent connected host=nas peer=1.2.3.4" → the text and its fields. Values may hold spaces. */
export function splitMessage(message: string): { text: string; fields: Field[] } {
  const found = [...message.matchAll(KEY)].map((m) => ({
    key: m[1]!,
    start: m.index! + (m[0].startsWith(" ") || m[0].startsWith("\t") ? 1 : 0),
    end: m.index! + m[0].length,
  }));
  if (found.length === 0) return { text: message, fields: [] };
  const fields = found.map((f, i) => ({
    key: f.key,
    value: message.slice(f.end, found[i + 1]?.start ?? message.length).trim(),
  }));
  return { text: message.slice(0, found[0]!.start).trim(), fields };
}

/** "domovoi_hub::agent_server::session" → "hub::session". */
export function shortTarget(target: string): string {
  const parts = target.split("::");
  const first = parts[0]!.replace(/^domovoi_/, "");
  return parts.length > 1 ? `${first}::${parts.at(-1)}` : first;
}

/** The level in one fixed-width word. */
export function levelWord(level: string): string {
  const l = level.toLowerCase();
  return l === "warn" ? "WARN" : l.toUpperCase().slice(0, 5);
}

/** Whether a line matches the typed filter (every word, anywhere, any case). */
export function matches(line: Line, query: string): boolean {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return true;
  const hay = `${line.message} ${line.target} ${line.level}`.toLowerCase();
  return words.every((w) => hay.includes(w));
}

/** The modules in the lines, most lines first. */
export function modulesOf(lines: readonly Line[]): { target: string; count: number }[] {
  const counts = new Map<string, number>();
  for (const l of lines) counts.set(l.target, (counts.get(l.target) ?? 0) + 1);
  return [...counts.entries()]
    .map(([target, count]) => ({ target, count }))
    .sort((a, b) => b.count - a.count || a.target.localeCompare(b.target));
}

/** How many lines of each level. */
export function levelCounts(lines: readonly Line[]): Record<string, number> {
  const out: Record<string, number> = {};
  for (const l of lines) out[l.level.toLowerCase()] = (out[l.level.toLowerCase()] ?? 0) + 1;
  return out;
}

/** The lines as plain text, one per line, for saving to a file. */
export function asText(lines: readonly Line[]): string {
  return lines
    .map((l) => `${l.at} ${levelWord(l.level).padEnd(5)} ${l.target} ${l.message}`)
    .join("\n");
}

/** The local day of a time, for the day separators. */
export function dayOf(at: string): string {
  return new Date(at).toLocaleDateString(undefined, {
    weekday: "long",
    day: "numeric",
    month: "long",
  });
}

/** "23:26:12" and ".412" for a line's time, in local time. */
export function clockOf(at: string): { time: string; ms: string } {
  const d = new Date(at);
  const pad = (n: number, w = 2) => String(n).padStart(w, "0");
  return {
    time: `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`,
    ms: `.${pad(d.getMilliseconds(), 3)}`,
  };
}
