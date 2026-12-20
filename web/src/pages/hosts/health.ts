/**
 * The host's latest readings, grouped by the check that reports them and set against that check's
 * levels: free space per disk against its free-space levels, memory, CPU heat, battery charge,
 * Totals come from the profile when the fact alone has none. Pure: it only shapes data.
 */
import type { Schemas } from "../../api/client";
import type { IconName } from "../../ui/icons";
import type { Zone } from "../../ui/Meter";
import type { Tone } from "../../ui/Stitch";
import { checkInfo } from "./checkCatalog";
import { effective, num, readingTone, type Values } from "./checkSettings";
import type { Vitals } from "./profile";

type Fact = Schemas["FactDto"];
type Check = Schemas["HostCheckDto"];

/** One reading. */
export type Reading = {
  name: string;
  value: string;
  sub: string | null;
  tone: Tone;
  meter: { fill: number; zones: Zone[]; label: string } | null;
  at: string;
};

/** The readings of one check. */
export type HealthGroup = {
  /** Unique among the groups: the check, or a name for readings that are not one check's levels. */
  id: string;
  /** The check whose levels the card links to; empty when it has none to show. */
  check: string;
  title: string;
  icon: IconName;
  tone: Tone;
  readings: Reading[];
};

const RANK: Record<Tone, number> = { red: 4, ochre: 3, blue: 2, sage: 1, soft: 0 };

/** Sizes in GiB for people: "824 GiB", "1.2 TiB", "3.5 GiB". */
export function gib(n: number): string {
  if (n >= 1024) return `${num(Number((n / 1024).toFixed(1)))} TiB`;
  return n >= 100 ? `${Math.round(n)} GiB` : `${num(Number(n.toFixed(1)))} GiB`;
}

function n(values: Values, key: string): number | null {
  const v = values[key];
  return typeof v === "number" ? v : null;
}

function disk(fact: Fact, total: number | undefined, values: Values): Reading {
  const mount = fact.key.slice("disk.".length, -".free_gib".length);
  const free = Number(fact.value);
  const own = ((values.mounts ?? {}) as Record<string, Values>)[mount] ?? {};
  const levels = { ...values, ...own };
  const w = n(levels, "warning_free_pct") ?? 15;
  const c = n(levels, "critical_free_pct") ?? 6;
  const base = { name: mount, value: `${gib(free)} free`, at: fact.observed_at };
  if (!total) return { ...base, sub: null, tone: "soft", meter: null };
  const pct = (free / total) * 100;
  let tone = readingTone(pct, { warning: "w", critical: "c", falls: true, top: 100 }, { w, c });
  const floor = n(levels, "floor_free_gib");
  if (tone === "ochre" && floor && free >= floor) tone = "sage";
  return {
    ...base,
    sub: `of ${gib(total)} · ${Math.round(pct)} % free`,
    tone,
    meter: {
      fill: 1 - pct / 100,
      zones: [
        { from: 1 - w / 100, to: 1 - c / 100, tone: "ochre" },
        { from: 1 - c / 100, to: 1, tone: "red" },
      ],
      label: `${mount}: ${Math.round(100 - pct)} % used; warns below ${num(w)} % free, critical below ${num(c)} %`,
    },
  };
}

function memory(fact: Fact, vitals: Vitals, values: Values): Reading {
  const avail = Number(fact.value);
  const total = vitals.memory?.totalGib;
  const w = n(values, "warning_available_gib") ?? 1.5;
  const c = n(values, "critical_available_gib");
  const tone = c !== null && avail <= c ? "red" : avail <= w ? "ochre" : "sage";
  const zones: Zone[] = total
    ? [
        { from: 1 - w / total, to: c !== null ? 1 - c / total : 1, tone: "ochre" },
        ...(c !== null ? [{ from: 1 - c / total, to: 1, tone: "red" as const }] : []),
      ]
    : [];
  return {
    name: "Memory",
    value: `${gib(avail)} available`,
    sub: total ? `of ${gib(total)}` : null,
    tone,
    meter: total
      ? {
          fill: 1 - avail / total,
          zones,
          label: `Memory: ${gib(avail)} available of ${gib(total)}; warns below ${num(w)} GiB`,
        }
      : null,
    at: fact.observed_at,
  };
}

function scaled(fact: Fact, name: string, top: number, values: Values, keys: [string, string]) {
  const v = Number(fact.value);
  const w = n(values, keys[0]);
  const c = n(values, keys[1]);
  const zones: Zone[] = [];
  if (w !== null) zones.push({ from: w / top, to: c !== null ? c / top : 1, tone: "ochre" });
  if (c !== null) zones.push({ from: c / top, to: 1, tone: "red" });
  const tone = c !== null && v >= c ? "red" : w !== null && v >= w ? "ochre" : "sage";
  const value = `${num(Number(v.toFixed(1)))} ${fact.unit ?? ""}`.trim();
  return {
    name,
    value,
    sub: w !== null ? `warns at ${num(w)} ${fact.unit ?? ""}`.trim() : null,
    tone,
    meter: { fill: v / top, zones, label: `${name}: ${value}` },
    at: fact.observed_at,
  } satisfies Reading;
}

function battery(fact: Fact, values: Values): Reading {
  const v = Number(fact.value);
  const low = n(values, "low_battery_pct") ?? 30;
  const name = fact.label.replace(/ charge$/, "");
  return {
    name,
    value: `${num(v)} %`,
    sub: `critical below ${num(low)} % on battery`,
    // Low charge is only critical while it runs on battery, which the fact does not say.
    tone: v <= low ? "ochre" : "sage",
    meter: {
      fill: v / 100,
      zones: [{ from: 0, to: low / 100, tone: "red" }],
      label: `${name}: ${num(v)} % charged`,
    },
    at: fact.observed_at,
  };
}

/** How long the host has been up, from the `system.uptime_days` fact: "21 h", "3.5 days". */
export function uptimeWords(facts: readonly Fact[]): string | null {
  const fact = facts.find((f) => f.key === "system.uptime_days");
  if (!fact) return null;
  const days = Number(fact.value);
  return days < 1
    ? `${Math.max(1, Math.round(days * 24))} h`
    : `${num(Number(days.toFixed(1)))} days`;
}

/**
 * Image ages come from the missing-containers check but are not about missing containers, and no
 * level applies to them: they get a card of their own.
 */
const IMAGE_AGE = "container.image_age";

/**
 * One row per disk: what it is (name, kind, temperature) against its SMART health, with the model
 * and hours under it, sorted by disk name. A disk read well before the others was asleep since;
 * the row says how long ago it was read.
 */
type DiskFacts = {
  health?: Fact;
  temp?: Fact;
  kind?: Fact;
  model?: Fact;
  hours?: Fact;
};

function smartReadings(facts: readonly Fact[]): Reading[] {
  const disks = new Map<string, DiskFacts>();
  for (const fact of facts) {
    const m = /^smart\.(.+)\.(health|temperature_c|kind|model|power_on_hours)$/.exec(fact.key);
    if (!m) continue;
    const disk = disks.get(m[1]!) ?? {};
    if (m[2] === "health") disk.health = fact;
    else if (m[2] === "temperature_c") disk.temp = fact;
    else if (m[2] === "kind") disk.kind = fact;
    else if (m[2] === "model") disk.model = fact;
    else disk.hours = fact;
    disks.set(m[1]!, disk);
  }
  const at = (d: DiskFacts) => (d.health ?? d.temp)?.observed_at ?? "1970-01-01T00:00:00Z";
  const newest = Math.max(...[...disks.values()].map((d) => Date.parse(at(d))));
  return [...disks.entries()]
    .sort(([a], [b]) => a.localeCompare(b, undefined, { numeric: true }))
    .map(([name, d]) => {
      const health = d.health ? String(d.health.value) : "unknown";
      const behind = Math.floor((newest - Date.parse(at(d))) / 3_600_000);
      // Kind and temperature sit beside the disk name so a disk reads as one compact line.
      const nameParts = [
        name,
        d.kind ? String(d.kind.value) : null,
        d.temp ? `${num(Number(d.temp.value))} °C` : null,
      ].filter((x): x is string => x !== null);
      const parts = [
        d.model ? String(d.model.value) : null,
        d.hours ? `${num(Number(d.hours.value))} h` : null,
        behind >= 2 ? `asleep, read ${behind} h before the others` : null,
      ].filter((x): x is string => x !== null);
      return {
        name: nameParts.join(" · "),
        value: health,
        sub: parts.length > 0 ? parts.join(" · ") : null,
        tone: health === "FAILED" ? "red" : health === "PASSED" ? "sage" : "soft",
        meter: null,
        at: at(d),
      } satisfies Reading;
    });
}

/** Which check reports `key`, by its prefix. */
function checkOf(key: string): string {
  if (key.startsWith("container.") && key.endsWith(".image_age_days")) return IMAGE_AGE;
  if (key.startsWith("disk.")) return "disk.free";
  if (key.startsWith("memory.")) return "memory.available";
  if (key.startsWith("temperature.cpu")) return "temperature.cpu";
  if (key.startsWith("power.")) return "power.supply";
  if (key.startsWith("smart.")) return "smart.health";
  if (key.startsWith("container")) return "container.expected_down";
  return "";
}

/** The readings by check, the check most in need first, then in the catalogue's order. */
export function healthGroups(facts: readonly Fact[], vitals: Vitals, checks: readonly Check[]) {
  const byCheck = new Map<string, Reading[]>();
  const settings = (key: string) =>
    effective(
      checkInfo(key),
      checks.find((c) => c.key === key),
    ).values;
  for (const fact of facts) {
    // Uptime is a fact about the machine, not a reading with levels; the side shows it.
    if (fact.key === "system.uptime_days") continue;
    const key = checkOf(fact.key);
    // SMART facts are paired per disk below.
    if (key === "smart.health") continue;
    const values = settings(key);
    let reading: Reading;
    if (key === "disk.free" && fact.key.endsWith(".free_gib")) {
      const mount = fact.key.slice("disk.".length, -".free_gib".length);
      reading = disk(fact, vitals.disks.find((d) => d.mount === mount)?.totalGib, values);
    } else if (fact.key === "memory.available_gib") reading = memory(fact, vitals, values);
    else if (fact.key === "temperature.cpu.max_c")
      reading = scaled(fact, "Hottest CPU sensor", 110, values, ["warning_c", "critical_c"]);
    else if (/^power\..+\.capacity_pct$/.test(fact.key)) reading = battery(fact, values);
    else if (key === IMAGE_AGE) {
      reading = {
        name: fact.label.replace(/^Image age of /, ""),
        value: `${num(Number(Number(fact.value).toFixed(1)))} days`,
        sub: null,
        tone: "soft",
        meter: null,
        at: fact.observed_at,
      };
    } else {
      let value = `${fact.value}${fact.unit ? ` ${fact.unit}` : ""}`;
      // Some checks repeat the label inside the value ("24/25 expected containers running");
      // the card shows the label beside the value, so the repetition is dropped.
      if (fact.label && value.toLowerCase().endsWith(fact.label.toLowerCase())) {
        value = value.slice(0, value.length - fact.label.length).trim();
      }
      reading = {
        name: fact.label,
        value,
        sub: null,
        tone: "soft",
        meter: null,
        at: fact.observed_at,
      };
    }
    byCheck.set(key, [...(byCheck.get(key) ?? []), reading]);
  }
  const smart = smartReadings(facts);
  if (smart.length > 0) byCheck.set("smart.health", smart);
  return [...byCheck.entries()]
    .map(([check, readings]): HealthGroup => {
      const tone = readings.reduce<Tone>((t, r) => (RANK[r.tone] > RANK[t] ? r.tone : t), "soft");
      if (check === IMAGE_AGE) {
        // Oldest first: an image that has not been pulled in months is what to look at.
        const days = (r: Reading) => Number.parseFloat(r.value);
        return {
          id: IMAGE_AGE,
          check: "",
          title: "Image age",
          icon: "hostContainer",
          tone: "sage",
          readings: [...readings].sort((a, b) => days(b) - days(a)),
        };
      }
      const info = checkInfo(check || "other");
      return {
        id: check || "other",
        check,
        title: check ? info.title : "Other readings",
        icon: ICONS[check] ?? "gauge",
        tone: tone === "soft" ? "sage" : tone,
        readings,
      };
    })
    .sort((a, b) => RANK[b.tone] - RANK[a.tone] || place(a.check) - place(b.check));
}

/** A check's place in the usual order; checks it does not know go last. */
function place(check: string): number {
  const i = ORDER.indexOf(check);
  return i < 0 ? ORDER.length : i;
}

const ICONS: Record<string, IconName> = {
  "disk.free": "disk",
  "memory.available": "memory",
  "temperature.cpu": "thermometer",
  "power.supply": "battery",
  "smart.health": "health",
  "container.expected_down": "hostContainer",
  [IMAGE_AGE]: "hostContainer",
};

const ORDER = Object.keys(ICONS);
