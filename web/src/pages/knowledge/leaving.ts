/**
 * Rows leaving a knowledge list right now (a fact withdrawn, a link removed, a proposal decided).
 * The list keeps such a row, folding it away, while the hub changes it and the list reloads, so
 * nothing vanishes in one frame; a refused change unfolds it again. Each list ("needs", "facts",
 * "links") keeps its own rows, because one decision can leave one list and stay in another.
 */
import { useSyncExternalStore } from "react";

/** The fold's length; a little longer than `--duration-slow`. */
const FOLD_MS = 320;

type Surface = "needs" | "facts" | "links";

let rows = new Map<string, unknown>();
const listeners = new Set<() => void>();

function set(next: Map<string, unknown>) {
  rows = next;
  for (const listener of listeners) listener();
}

function leave(surface: Surface, id: string, item: unknown) {
  set(new Map(rows).set(`${surface}:${id}`, item));
}

function stay(surface: Surface, id: string) {
  const next = new Map(rows);
  next.delete(`${surface}:${id}`);
  set(next);
}

/**
 * Folds `item` away from `surface` while `run` changes it; once done the row is let go after its
 * fold. A failure unfolds it and rethrows, for the row to say why.
 */
export async function foldAway<T extends { id: string }>(
  surface: Surface,
  item: T,
  run: () => Promise<unknown>,
): Promise<void> {
  leave(surface, item.id, item);
  try {
    await run();
    window.setTimeout(() => stay(surface, item.id), FOLD_MS);
  } catch (error) {
    stay(surface, item.id);
    throw error;
  }
}

/** The rows leaving `surface`, by id. */
export function useLeaving<T>(surface: Surface): ReadonlyMap<string, T> {
  const all = useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => rows,
  );
  const out = new Map<string, T>();
  const prefix = `${surface}:`;
  for (const [key, item] of all) {
    if (key.startsWith(prefix)) out.set(key.slice(prefix.length), item as T);
  }
  return out;
}

/**
 * `items` with each leaving row as it was when it began to leave: put back if a reload dropped
 * it, and kept as it was if a reload changed it (a re-checked fact is no longer an ask), so it
 * folds away looking the same instead of vanishing.
 */
export function withLeaving<T extends { id: string }>(
  items: readonly T[],
  gone: ReadonlyMap<string, T>,
): T[] {
  const out = items.map((i) => gone.get(i.id) ?? i);
  for (const [id, item] of gone) {
    if (!out.some((i) => i.id === id)) out.push(item);
  }
  return out;
}
