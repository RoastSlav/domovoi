/**
 * Which incident commands are legal in which state, mirroring the hub's state machine. A
 * command that cannot run returns the plain reason its button shows.
 */
import { clock } from "./tone";

type State = { status: string; muted_until?: string | null };

function closed(status: string): string | undefined {
  if (status === "pending") {
    return "It is still being confirmed and is not open yet.";
  }
  if (status === "resolved") {
    return "This incident is resolved.";
  }
  return undefined;
}

/** Why Acknowledge cannot run, or nothing when it can (open or muted). */
export function ackBlocked({ status }: State): string | undefined {
  if (status === "acked") {
    return "You already acknowledged it.";
  }
  return closed(status);
}

/** Why Mute cannot run, or nothing when it can (open or acknowledged). */
export function muteBlocked({ status, muted_until }: State): string | undefined {
  if (status === "muted") {
    return muted_until ? `Already muted until ${clock(muted_until)}.` : "Already muted.";
  }
  return closed(status);
}

/** Why Dismiss cannot run, or nothing when it can (open, acknowledged or muted). */
export function dismissBlocked({ status }: State): string | undefined {
  return closed(status);
}

/** Minutes from now until the next 08:00 in the viewer's zone. */
export function minutesUntilMorning(now: Date = new Date()): number {
  const morning = new Date(now);
  morning.setHours(8, 0, 0, 0);
  if (morning <= now) {
    morning.setDate(morning.getDate() + 1);
  }
  return Math.ceil((morning.getTime() - now.getTime()) / 60_000);
}

/** The longest mute the hub accepts: 7 days. */
export const MUTE_MAX_MINUTES = 10_080;
