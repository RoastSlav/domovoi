/** Times in this area: relative words on screen, the exact RFC 3339 time on `dateTime`. */

/** Plain relative words for a past time, such as "18 min ago" or "3 days ago". */
export function relative(iso: string, now: number = Date.now()): string {
  const seconds = Math.round((now - new Date(iso).getTime()) / 1000);
  if (seconds < 0) {
    return future(-seconds);
  }
  if (seconds < 45) {
    return "just now";
  }
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) {
    return `${minutes} min ago`;
  }
  const hours = Math.round(minutes / 60);
  if (hours < 24) {
    return `${hours} h ago`;
  }
  const days = Math.round(hours / 24);
  return days === 1 ? "yesterday" : `${days} days ago`;
}

function future(seconds: number): string {
  const minutes = Math.max(1, Math.round(seconds / 60));
  if (minutes < 60) {
    return `in ${minutes} min`;
  }
  return `in ${Math.round(minutes / 60)} h`;
}

/** Day and clock time in the viewer's zone, such as "29 Nov, 14:05". */
export function absolute(iso: string): string {
  return new Date(iso).toLocaleString([], {
    day: "numeric",
    month: "short",
    hour: "2-digit",
    hourCycle: "h23",
    minute: "2-digit",
  });
}

/** A relative time whose machine-readable value is the exact time. */
export function Time({ at, exact }: { at: string; exact?: boolean }) {
  return <time dateTime={at}>{exact ? absolute(at) : relative(at)}</time>;
}
