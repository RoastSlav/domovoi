/**
 * The hub writes times into its text in UTC ("08:13 UTC", "2026-12-04 15:42 UTC"). These
 * helpers rewrite them into the viewer's own time zone, so every time on screen agrees, and
 * convert the daily and dated windows a person types between their own clock and UTC. Every
 * function takes the zone (and "now" where it matters); the defaults are the browser's.
 */

const UTC_TIME =
  /(?<![\d:-])(?:(\d{4})-(\d\d)-(\d\d) )?(\d\d):(\d\d)(?::(\d\d))? UTC(?![A-Za-z0-9])/g;

/** The parts of an instant in `zone` (the browser's zone when omitted). */
function partsIn(date: Date, zone: string | undefined): Record<string, string> {
  const fmt = new Intl.DateTimeFormat("en-US", {
    timeZone: zone,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hourCycle: "h23",
  });
  const out: Record<string, string> = {};
  for (const p of fmt.formatToParts(date)) out[p.type] = p.value;
  return out;
}

/**
 * Rewrites every UTC time in `text` into local time. `YYYY-MM-DD HH:MM[:SS] UTC` becomes
 * `YYYY-MM-DD HH:MM[:SS]`; a bare `HH:MM UTC` becomes `HH:MM`, its offset taken from the day of
 * `reference` (when the text was written) or today. `zone` is an IANA name; the default is the
 * browser's zone. Anything else in the text is left as it is.
 */
export function localizeTimes(text: string, reference?: Date | string, zone?: string): string {
  if (!text.includes("UTC")) return text;
  const ref = reference === undefined ? new Date() : new Date(reference);
  const refDay = Number.isNaN(ref.getTime()) ? new Date() : ref;
  return text.replace(UTC_TIME, (whole, y, mo, d, h, mi, s) => {
    const base = y
      ? Date.UTC(+y, +mo - 1, +d, +h, +mi, s ? +s : 0)
      : Date.UTC(
          refDay.getUTCFullYear(),
          refDay.getUTCMonth(),
          refDay.getUTCDate(),
          +h,
          +mi,
          s ? +s : 0,
        );
    const date = new Date(base);
    if (Number.isNaN(date.getTime())) return whole;
    const p = partsIn(date, zone);
    const clock = `${p.hour}:${p.minute}${s ? `:${p.second}` : ""}`;
    return y ? `${p.year}-${p.month}-${p.day} ${clock}` : clock;
  });
}

/** The browser's time zone name, such as "Europe/Sofia". */
export function browserZone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";
}

const DAY = 24 * 60;

/** Minutes `zone` is ahead of UTC at the instant `at`. */
export function zoneOffsetMinutes(at: Date, zone: string = browserZone()): number {
  const parts = new Intl.DateTimeFormat("en-US", {
    timeZone: zone,
    hourCycle: "h23",
    year: "numeric",
    month: "numeric",
    day: "numeric",
    hour: "numeric",
    minute: "numeric",
    second: "numeric",
  }).formatToParts(at);
  const n = (type: string) => Number(parts.find((p) => p.type === type)?.value ?? 0);
  const asUtc = Date.UTC(n("year"), n("month") - 1, n("day"), n("hour"), n("minute"), n("second"));
  return Math.round((asUtc - Math.floor(at.getTime() / 1000) * 1000) / 60000);
}

const pad = (n: number) => String(n).padStart(2, "0");

function shiftClock(hhmm: string, minutes: number): string {
  const m = /^(\d{1,2}):(\d{2})/.exec(hhmm);
  if (!m) return hhmm;
  const total = (((Number(m[1]) * 60 + Number(m[2]) + minutes) % DAY) + DAY) % DAY;
  return `${pad(Math.floor(total / 60))}:${pad(total % 60)}`;
}

/** A daily "HH:MM" in UTC as the clock reads in `zone`, using the zone's offset on `now`. */
export function utcClockToLocal(
  hhmm: string,
  zone: string = browserZone(),
  now: Date = new Date(),
): string {
  return shiftClock(hhmm, zoneOffsetMinutes(now, zone));
}

/** A daily "HH:MM" as typed in `zone`, as UTC, using the zone's offset on `now`. */
export function localClockToUtc(
  hhmm: string,
  zone: string = browserZone(),
  now: Date = new Date(),
): string {
  return shiftClock(hhmm, -zoneOffsetMinutes(now, zone));
}

/** A UTC ISO instant as "YYYY-MM-DDTHH:MM" in `zone`, the value a datetime-local input holds. */
export function utcIsoToLocalInput(iso: string, zone: string = browserZone()): string {
  const at = new Date(iso);
  if (Number.isNaN(at.getTime())) return "";
  const shifted = new Date(at.getTime() + zoneOffsetMinutes(at, zone) * 60000);
  return shifted.toISOString().slice(0, 16);
}

/** A datetime-local value typed in `zone` as the exact UTC ISO instant ("…:00Z"). */
export function localInputToUtcIso(input: string, zone: string = browserZone()): string {
  const wall = new Date(`${input}:00Z`).getTime();
  if (Number.isNaN(wall)) return "";
  // The offset depends on the instant, so settle it in two steps (exact except in a skipped hour).
  let guess = wall - zoneOffsetMinutes(new Date(wall), zone) * 60000;
  guess = wall - zoneOffsetMinutes(new Date(guess), zone) * 60000;
  return `${new Date(guess).toISOString().slice(0, 19)}Z`;
}
