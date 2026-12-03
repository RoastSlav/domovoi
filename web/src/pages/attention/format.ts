/** Plain-word time and number formatting shared by Home and Attention. */

const WORDS = [
  "Zero",
  "One",
  "Two",
  "Three",
  "Four",
  "Five",
  "Six",
  "Seven",
  "Eight",
  "Nine",
  "Ten",
];

/** A count as a capitalised word up to ten ("Two"), digits above. */
export function countWord(n: number): string {
  return WORDS[n] ?? String(n);
}

/** Milliseconds since the epoch for an RFC 3339 time, or NaN. */
export function ms(iso: string | null | undefined): number {
  return iso ? Date.parse(iso) : Number.NaN;
}

/** "just now", "40 s ago", "18 min ago", "2 h ago", "3 d ago". */
export function ago(iso: string | null | undefined, now: number): string {
  const at = ms(iso);
  if (Number.isNaN(at)) {
    return "";
  }
  const seconds = Math.max(0, Math.round((now - at) / 1000));
  if (seconds < 5) {
    return "just now";
  }
  if (seconds < 60) {
    return `${seconds} s ago`;
  }
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) {
    return `${minutes} min ago`;
  }
  const hours = Math.floor(minutes / 60);
  if (hours < 48) {
    return `${hours} h ago`;
  }
  return `${Math.floor(hours / 24)} d ago`;
}

/** A duration as "42 min", "3 h 10 min" or "2 d 4 h". */
export function duration(milliseconds: number): string {
  const minutes = Math.max(0, Math.round(milliseconds / 60_000));
  if (minutes < 60) {
    return `${minutes} min`;
  }
  const hours = Math.floor(minutes / 60);
  if (hours < 48) {
    const rest = minutes % 60;
    return rest ? `${hours} h ${rest} min` : `${hours} h`;
  }
  const days = Math.floor(hours / 24);
  const rest = hours % 24;
  return rest ? `${days} d ${rest} h` : `${days} d`;
}

/** How long until `iso`, or null when it has passed. */
export function timeLeft(iso: string | null | undefined, now: number): string | null {
  const at = ms(iso);
  if (Number.isNaN(at) || at <= now) {
    return null;
  }
  return duration(at - now);
}

/** Local wall-clock time, "08:00". */
export function clock(iso: string | number): string {
  const date = new Date(iso);
  const hh = String(date.getHours()).padStart(2, "0");
  const mm = String(date.getMinutes()).padStart(2, "0");
  return `${hh}:${mm}`;
}

function dayStart(at: number): number {
  const date = new Date(at);
  date.setHours(0, 0, 0, 0);
  return date.getTime();
}

/** "Today", "Yesterday" or a short date such as "27 Nov". */
export function dayLabel(at: number, now: number): string {
  const days = Math.round((dayStart(now) - dayStart(at)) / 86_400_000);
  if (days === 0) {
    return "Today";
  }
  if (days === 1) {
    return "Yesterday";
  }
  return new Date(at).toLocaleDateString("en-GB", { day: "numeric", month: "short" });
}
