/**
 * Conversations being deleted right now. The list folds their rows away while the hub deletes
 * them, so a row leaves smoothly instead of vanishing when the list reloads; a refused delete
 * unfolds it again.
 */
import { useSyncExternalStore } from "react";
import type { Schemas } from "../../api/client";

type Item = Schemas["ConversationSummaryDto"];

/** A row being deleted, kept with where it stood so it can fold away in place. */
export type Leaving = { item: Item; index: number };

let leaving = new Map<string, Leaving>();
const listeners = new Set<() => void>();

function emit() {
  for (const listener of listeners) listener();
}

/** Marks a row as leaving (with its place), or back again when the delete failed. */
export function setLeaving(id: string, row: Leaving | null) {
  const next = new Map(leaving);
  if (row) next.set(id, row);
  else next.delete(id);
  leaving = next;
  emit();
}

/**
 * `items` with every leaving row put back where it stood, so a list that reloads before the fold
 * has finished still draws the row folding away.
 */
export function withLeaving(items: readonly Item[], rows: ReadonlyMap<string, Leaving>): Item[] {
  const out = [...items];
  for (const [id, row] of rows) {
    if (!out.some((i) => i.id === id)) out.splice(Math.min(row.index, out.length), 0, row.item);
  }
  return out;
}

/** The rows being deleted now, by id. */
export function useLeaving(): ReadonlyMap<string, Leaving> {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => leaving,
  );
}
