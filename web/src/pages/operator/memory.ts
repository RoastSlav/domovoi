/**
 * How much of a conversation the Operator still remembers. With each new question the hub sends
 * the model the newest earlier messages, newest first, while they fit: at most `MAX_TURNS`
 * messages, each cut to `TURN_BYTES`, `HISTORY_BYTES` in all; older ones are left out. These are
 * the hub's own limits (the engine's chat answers); keep them in step with it. Secrets are
 * removed before sending, so the real size can be a little smaller than counted here.
 */
import type { Message } from "./data";

/** The most earlier messages sent with a new question. */
export const MAX_TURNS = 20;
/** The most bytes of earlier messages sent with a new question. */
export const HISTORY_BYTES = 16 * 1024;
/** The most bytes of one earlier message. */
export const TURN_BYTES = 2 * 1024;
/** The most bytes of the host overview that opens each question in a host chat. */
export const OVERVIEW_BYTES = 8 * 1024;

const encoder = new TextEncoder();

/** What the Operator remembers of a conversation. */
export type Memory = {
  /** Messages it would be sent with the next question. */
  remembered: number;
  /** Settled messages in the conversation. */
  total: number;
  /** Bytes of those remembered messages. */
  bytes: number;
  /** The oldest remembered message, or null when it remembers nothing. */
  firstRemembered: string | null;
};

/** Counts what the next question would carry. Answers being written are not memory yet. */
export function memoryOf(messages: readonly Message[]): Memory {
  const settled = messages.filter((m) => m.text && (m.role === "user" || m.status === "complete"));
  let bytes = 0;
  let remembered = 0;
  let firstRemembered: string | null = null;
  for (const m of [...settled].reverse()) {
    if (remembered >= MAX_TURNS) break;
    const size = Math.min(encoder.encode(m.text).length, TURN_BYTES);
    if (bytes + size > HISTORY_BYTES) break;
    bytes += size;
    remembered += 1;
    firstRemembered = m.id;
  }
  return { remembered, total: settled.length, bytes, firstRemembered };
}

/** About four bytes of English text make one model token; the hub counts bytes. */
const BYTES_PER_TOKEN = 4;

/** Bytes as roughly how many tokens: "780", "1.2k", "4k". */
export function tokens(bytes: number): string {
  const n = Math.round(bytes / BYTES_PER_TOKEN);
  if (n < 1000) return String(n);
  const k = n / 1000;
  return `${k < 10 ? Number(k.toFixed(1)) : Math.round(k)}k`;
}
