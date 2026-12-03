/**
 * Folds runs of look-alike entries (the same area, by the same actor, one after another) into
 * one line, so a burst of draft saves or scans does not bury the rest of the day. A run opens
 * in place to its entries. Short runs stay as they are.
 */
import { groupOf, sentence, whoOf, type Row } from "./words";

/** A row with the page it came on and its place in the whole list. */
export type Placed = { row: Row; page: number; n: number };

/** One line of a day: a single entry, or a folded run of them (newest first). */
export type Line = { kind: "one"; item: Placed } | { kind: "run"; items: Placed[] };

/** Runs shorter than this stay unfolded. */
export const MIN_RUN = 4;

function key(row: Row): string {
  const who = whoOf(row.actor);
  return `${groupOf(row.kind).key}|${who.name}|${who.part ?? ""}`;
}

/** The day's entries as lines, with runs of `MIN_RUN` or more look-alikes folded. */
export function fold(items: readonly Placed[]): Line[] {
  const lines: Line[] = [];
  let i = 0;
  while (i < items.length) {
    const first = items[i];
    if (!first) break;
    const k = key(first.row);
    let j = i + 1;
    while (j < items.length) {
      const next = items[j];
      if (!next || key(next.row) !== k) break;
      j += 1;
    }
    const run = items.slice(i, j);
    if (run.length >= MIN_RUN) lines.push({ kind: "run", items: run });
    else for (const item of run) lines.push({ kind: "one", item });
    i = j;
  }
  return lines;
}

/** What a run holds, most frequent first: "Saved the policy draft ×9". */
export function runSummary(rows: readonly Row[]): { text: string; count: number }[] {
  const counts = new Map<string, number>();
  for (const row of rows) {
    const s = sentence(row);
    counts.set(s, (counts.get(s) ?? 0) + 1);
  }
  return [...counts.entries()]
    .map(([text, count]) => ({ text, count }))
    .sort((a, b) => b.count - a.count);
}
