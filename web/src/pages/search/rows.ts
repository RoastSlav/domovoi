/** The palette's rows, in order, with the group each one starts. */
import { START_ITEMS } from "./catalog";
import { KIND_LABEL, type Hit } from "./hits";
import { askHit, fromLocal } from "./localHits";
import { readRecent, type Group } from "./queries";

/** A row of the palette; `heading` is set on the first row of a group. */
export type Row = { hit: Hit; heading?: string; count?: number };

/** Before anything is typed, in two lists: what was opened lately, and places to go. */
export function startLists(): { recent: Hit[]; places: Hit[] } {
  const rows = startRows();
  const split = rows.findIndex((r) => r.heading === "Go to");
  const at = split < 0 ? rows.length : split;
  return { recent: rows.slice(0, at).map((r) => r.hit), places: rows.slice(at).map((r) => r.hit) };
}

/** Before anything is typed: what was opened lately, then places to go. */
export function startRows(): Row[] {
  const recent = readRecent();
  const rows: Row[] = recent.map((r, i) => ({
    hit: { ...r, marks: [], score: 0 },
    heading: i === 0 ? "Recently opened" : undefined,
  }));
  const taken = new Set(recent.map((r) => r.key));
  const go = START_ITEMS.filter((item) => !taken.has(`${item.kind}:${item.id}`));
  go.forEach((item, i) => {
    rows.push({
      hit: fromLocal(item, { score: 0, marks: [] }),
      heading: i === 0 ? "Go to" : undefined,
    });
  });
  return rows;
}

/**
 * The results as rows: each group under its heading with how many matched, then the row that
 * asks the Operator. The best hit leads its group and the group with the best hit comes first.
 */
export function resultRows(groups: readonly Group[], text: string): Row[] {
  const rows: Row[] = [];
  for (const group of groups) {
    group.hits.forEach((hit, i) => {
      rows.push(i === 0 ? { hit, heading: KIND_LABEL[group.kind], count: group.total } : { hit });
    });
  }
  const question = text.trim();
  if (question) rows.push({ hit: askHit(question), heading: "Ask" });
  return rows;
}

/** How many results there are in all, for "See all". */
export function resultCount(groups: readonly Group[]): number {
  return groups.reduce((sum, g) => sum + g.total, 0);
}

/** The index of the first row of the next (or previous) group from `at`, wrapping round. */
export function groupStep(rows: readonly Row[], at: number, step: 1 | -1): number {
  const starts = rows.flatMap((r, i) => (r.heading ? [i] : []));
  const first = starts[0];
  if (first === undefined) return at;
  if (step === 1) return starts.find((s) => s > at) ?? first;
  const before = starts.filter((s) => s < at);
  const own = before.at(-1);
  // From inside a group, the first step back goes to that group's start.
  if (own !== undefined && at > own) return own;
  return before.at(-2) ?? starts.at(-1) ?? first;
}
