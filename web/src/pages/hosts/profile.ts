/**
 * Reads the host profile the hub writes (a fixed Markdown layout: a summary, recent changes, then
 * one section per tool) into parts a page can show: the machine in a few facts, what changed, each
 * tool's output or why it did not answer, and the vitals in the Overview section.
 */
import type { Schemas } from "../../api/client";
import { localizeTimes } from "../../ui/localTimes";
import type { IconName } from "../../ui/icons";

/** One tool's part of the profile. */
export type Section = {
  title: string;
  /** The tool's name in words, such as "Busiest processes". */
  label: string;
  icon: IconName;
  ok: boolean;
  /** The tool's output when it answered. */
  output: string | null;
  /** Why it did not answer, in one sentence. */
  reason: string | null;
  /** Where to fix it, when the page knows. */
  fix: { label: string; tab: string } | null;
};

/** A disk as the Overview section reports it. */
export type Disk = { mount: string; fs: string; freeGib: number; totalGib: number };

/** The parts of a profile. */
export type ParsedProfile = {
  agent: string | null;
  /** "Omarchy on x86_64, kernel 7.2.15-4-omarchy". */
  system: string | null;
  /** "12 logical CPUs, 30 GiB memory". */
  hardware: string | null;
  changes: { at: string; what: string }[];
  sections: Section[];
  /** Read skills that need arguments, so the profile does not run them. */
  notCollected: string[];
  vitals: Vitals;
};

/** The Overview section's numbers. */
export type Vitals = {
  uptime: string | null;
  load: string | null;
  memory: { availableGib: number; totalGib: number } | null;
  swap: { usedGib: number; totalGib: number } | null;
  disks: Disk[];
};

const LABELS: Record<string, [string, IconName]> = {
  Overview: ["Overview", "gauge"],
  Containers: ["Containers", "hostContainer"],
  "Listening ports": ["Listening ports", "port"],
  "Kernel messages (24 h)": ["Kernel messages, last 24 h", "cpu"],
  hardware_health: ["Hardware health", "health"],
  log_summary: ["Warnings in the system log", "note"],
  power_status: ["Power", "plug"],
  service_list: ["Running services", "settings"],
  system_overview: ["System overview", "gauge"],
  top_processes: ["Busiest processes", "running"],
};

function words(title: string): [string, IconName] {
  const known = LABELS[title];
  if (known) return known;
  const text = title.replaceAll("_", " ");
  return [text.charAt(0).toUpperCase() + text.slice(1), "note"];
}

/** The part of `markdown` under the heading `## name`, up to the next `## `. */
function part(markdown: string, name: string): string {
  const start = markdown.indexOf(`\n## ${name}\n`);
  if (start < 0) return "";
  const body = markdown.slice(start + name.length + 5);
  const end = body.search(/\n## /);
  return end < 0 ? body : body.slice(0, end);
}

/** The text inside the first fenced block, or the plain text when there is none. */
function fenced(text: string): string {
  const m = text.match(/```[^\n]*\n([\s\S]*?)```/);
  return (m ? m[1]! : text).replace(/\s+$/, "");
}

/** "rejected by agent: Unavailable: Docker is not enabled …" → the sentence that matters. */
function reasonOf(text: string): string {
  const raw = text.replace(/^The tool did not answer:\s*/, "").trim();
  const core = raw
    .replace(/^rejected by agent:\s*/i, "")
    .replace(/^unavailable:\s*/i, "")
    .replace(/\s*\(see [^)]*\)\.?$/i, "")
    .replace(/;\s*set \[docker\].*$/i, "")
    .replace(/\s*\(absent\)/i, "")
    .trim();
  const sentence = core.charAt(0).toUpperCase() + core.slice(1);
  return /[.!?]$/.test(sentence) ? sentence : `${sentence}.`;
}

function fixFor(reason: string): Section["fix"] {
  if (/docker is not enabled/i.test(reason)) {
    return { label: "Turn on container checks", tab: "checks&check=containers" };
  }
  if (/skill runner/i.test(reason)) return { label: "See why skills cannot run", tab: "skills" };
  return null;
}

function sectionsOf(markdown: string, oks: Schemas["ProfileSectionDto"][]): Section[] {
  const details = part(markdown, "Details");
  const chunks = details.split(/\n(?=### )/).filter((c) => c.startsWith("### "));
  const text = new Map(chunks.map((c) => [c.slice(4, c.indexOf("\n")).trim(), c]));
  return oks
    .filter((s) => s.title !== "Not collected")
    .map((s) => {
      const chunk = text.get(s.title) ?? "";
      const body = chunk.slice(chunk.indexOf("\n") + 1).trim();
      const failed = !s.ok || body.startsWith("The tool did not answer");
      const reason = failed ? reasonOf(body || "It did not answer.") : null;
      const [label, icon] = words(s.title);
      return {
        title: s.title,
        label,
        icon,
        ok: !failed,
        output: failed ? null : fenced(body),
        reason,
        fix: reason ? fixFor(reason) : null,
      };
    });
}

const GIB = String.raw`([\d.]+) GiB`;

function vitalsOf(overview: string | null): Vitals {
  const text = overview ?? "";
  const mem = text.match(new RegExp(`memory: ${GIB} available of ${GIB}`));
  const swap = text.match(new RegExp(`swap: ${GIB} used of ${GIB}`));
  const disks = [
    ...text.matchAll(new RegExp(`^\\s+(\\S.*?) \\(([^)]+)\\): ${GIB} free of ${GIB}`, "gm")),
  ].map((m) => ({ mount: m[1]!, fs: m[2]!, freeGib: Number(m[3]), totalGib: Number(m[4]) }));
  return {
    uptime: text.match(/uptime: (.+)/)?.[1]?.trim() ?? null,
    load: text.match(/load: (.+)/)?.[1]?.trim() ?? null,
    memory: mem ? { availableGib: Number(mem[1]), totalGib: Number(mem[2]) } : null,
    swap: swap ? { usedGib: Number(swap[1]), totalGib: Number(swap[2]) } : null,
    disks,
  };
}

/** Reads a profile into its parts. */
export function parseProfile(profile: Schemas["ProfileDto"]): ParsedProfile {
  const md = `\n${profile.markdown}`;
  const summary = part(md, "Summary").trim().split("\n");
  const changes = part(md, "Recent changes")
    .split("\n")
    .map((l) => l.match(/^- (\d{4}-\d\d-\d\d \d\d:\d\d) UTC: (.+)$/))
    .filter((m): m is RegExpMatchArray => m !== null)
    .map((m) => ({ at: `${m[1]!.replace(" ", "T")}:00Z`, what: localizeTimes(m[2]!) }));
  const sections = sectionsOf(md, profile.sections);
  const skipped = md.match(/need arguments, so the profile does not run them: ([^.\n]+)/);
  return {
    agent: md.match(/Agent version ([^\s]+?)\.?\n/)?.[1] ?? null,
    system: summary[0]?.trim() || null,
    hardware: summary[1]?.trim() || null,
    changes,
    sections,
    notCollected: skipped ? skipped[1]!.split(",").map((s) => s.trim()) : [],
    vitals: vitalsOf(sections.find((s) => s.title === "Overview")?.output ?? null),
  };
}

/** Running services listed in the profile, for suggestions when choosing units to watch. */
export function servicesOf(parsed: ParsedProfile | null): string[] {
  const out = parsed?.sections.find((s) => s.title === "service_list")?.output ?? "";
  return [...out.matchAll(/^(\S+\.service)\s/gm)].map((m) => m[1]!);
}

/** A one-line glimpse of a section's output, so the list says something before it is opened. */
export function glimpse(section: Section): string {
  const out = section.output ?? "";
  const lines = out.split("\n").filter((l) => l.trim() && !l.startsWith("(read by"));
  switch (section.title) {
    case "Listening ports":
      return `${lines.length} listening sockets`;
    case "Kernel messages (24 h)":
      return lines.length ? `${lines.length} messages` : "No messages";
    case "service_list":
      return `${lines.filter((l) => /\.service\s/.test(l)).length} running services`;
    case "top_processes": {
      const top = lines
        .find((l) => /^\s*\d+\s/.test(l))
        ?.trim()
        .split(/\s+/);
      return top ? `Busiest: ${top.slice(6).join(" ")} at ${top[2]} % CPU` : "";
    }
    case "log_summary": {
      const top = lines
        .find((l) => /^\s*\d+\s/.test(l))
        ?.trim()
        .split(/\s+/);
      return top ? `Most from ${top.slice(1).join(" ")} (${top[0]} in 24 h)` : "";
    }
    default:
      return lines.find((l) => !l.startsWith("==") && !l.endsWith(":"))?.trim() ?? "";
  }
}
