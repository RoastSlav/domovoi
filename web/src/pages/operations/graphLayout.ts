/**
 * Lays an operation's trace out as a graph: one band per cycle, one column per phase in the
 * order the phases began, the steps of a phase stacked in order, and only the links the trace
 * records (plus a step's parent when no link already joins them). Nothing is invented: steps
 * the trace does not link stay unlinked. Pure, so the layout is tested without a browser.
 *
 * Links run at right angles with rounded corners, each on its own track, and never through a
 * step: to the next column through the gap between them; past a column (or back) along a channel
 * under the band's steps; to another cycle through the gap between the bands. Every link that
 * enters a step comes in from its left, down the free lane beside its column.
 */
import type { Schemas } from "../../api/client";
import { route, type Raw } from "./graphRoutes";
import {
  BAND_GAP,
  CHANNEL_FIRST,
  CHANNEL_STEP,
  COL_GAP,
  NODE_H,
  NODE_W,
  RIGHT_ROOM,
} from "./graphSizes";

export { NODE_H, NODE_W } from "./graphSizes";

type Step = Schemas["TraceStepDto"];
type Edge = Schemas["TraceEdgeDto"];

const ROW_GAP = 18;
const BAND_HEAD = 44;
const BAND_PAD = 16;
const PAD = 16;
/** Room left of the first column for the lanes into it. */
const LEFT = 64;

/** A step with its place. */
export type PlacedStep = { step: Step; x: number; y: number; cycle: number };

/** A cycle's band and the phase columns inside it. */
export type Band = {
  cycle: number;
  y: number;
  height: number;
  /** Where the band's steps end, so channels can run under them. */
  bottom: number;
  columns: Array<{ phase: string; x: number }>;
};

/** A drawn link from an earlier step to the step that depends on it. */
export type Link = { from: string; to: string; kind: string; kinds: string[]; d: string };

/** The whole layout. */
export type Layout = {
  nodes: PlacedStep[];
  bands: Band[];
  links: Link[];
  width: number;
  height: number;
};

/** When two steps are joined more than once, the link drawn is the one that says the most. */
const RANK = ["retry_of", "verifies", "answers", "caused_by", "depends_on", "parent"];

/** The links of the trace, one per pair of steps, from the earlier step to the later. */
function linksOf(nodes: PlacedStep[], edges: readonly Edge[]): Raw[] {
  const byId = new Map(nodes.map((n) => [n.step.id, n]));
  const pairs = new Map<string, Raw>();
  const add = (from: string, to: string, kind: string) => {
    const a = byId.get(from);
    const b = byId.get(to);
    if (!a || !b) return;
    const key = `${from}>${to}`;
    const had = pairs.get(key);
    if (!had) {
      pairs.set(key, { from, to, kind, kinds: [kind], a, b });
      return;
    }
    if (!had.kinds.includes(kind)) had.kinds.push(kind);
    if (RANK.indexOf(kind) < RANK.indexOf(had.kind)) had.kind = kind;
  };
  for (const edge of edges) add(edge.to, edge.from, edge.kind);
  for (const node of nodes) {
    const parent = node.step.parent;
    if (parent && !pairs.has(`${parent}>${node.step.id}`)) add(parent, node.step.id, "parent");
  }
  return [...pairs.values()];
}

/** How many links of a band need a channel under its steps (past a column, or backwards). */
function channelsIn(raws: Raw[], cycle: number, columnOf: (n: PlacedStep) => number): number {
  return raws.filter((r) => {
    if (r.a.cycle !== cycle || r.b.cycle !== cycle) return false;
    const gap = columnOf(r.b) - columnOf(r.a);
    return gap > 1 || gap < 0;
  }).length;
}

/** Places every step and routes every link. */
export function layoutTrace(steps: readonly Step[], edges: readonly Edge[]): Layout {
  const cycles = [...new Set(steps.map((s) => s.cycle))].sort((a, b) => a - b);
  // First every step gets its column and row; the bands' heights wait for the links.
  const placed: Array<{ step: Step; cycle: number; column: number; row: number }> = [];
  const columnsOf = new Map<number, string[]>();
  for (const cycle of cycles) {
    const inCycle = steps.filter((s) => s.cycle === cycle);
    const phases: string[] = [];
    for (const s of inCycle) if (!phases.includes(s.phase)) phases.push(s.phase);
    columnsOf.set(cycle, phases);
    phases.forEach((phase, column) => {
      inCycle
        .filter((s) => s.phase === phase)
        .forEach((step, row) => placed.push({ step, cycle, column, row }));
    });
  }
  const colX = (column: number) => LEFT + column * (NODE_W + COL_GAP);
  // Provisional places, to find which links need channels.
  const draft: PlacedStep[] = placed.map((p) => ({
    step: p.step,
    cycle: p.cycle,
    x: colX(p.column),
    y: p.row * (NODE_H + ROW_GAP),
  }));
  const columnOf = (n: PlacedStep) => (n.x - LEFT) / (NODE_W + COL_GAP);
  const draftRaws = linksOf(draft, edges);

  const bands: Band[] = [];
  const nodes: PlacedStep[] = [];
  let top = PAD;
  let width = 0;
  for (const cycle of cycles) {
    const phases = columnsOf.get(cycle)!;
    const inBand = placed.filter((p) => p.cycle === cycle);
    const rows = Math.max(...inBand.map((p) => p.row)) + 1;
    const bottom = top + BAND_HEAD + rows * (NODE_H + ROW_GAP) - ROW_GAP;
    const channels = channelsIn(draftRaws, cycle, columnOf);
    const room = channels ? CHANNEL_FIRST + channels * CHANNEL_STEP : 0;
    const height = bottom - top + room + BAND_PAD;
    for (const p of inBand) {
      nodes.push({
        step: p.step,
        cycle,
        x: colX(p.column),
        y: top + BAND_HEAD + p.row * (NODE_H + ROW_GAP),
      });
    }
    bands.push({
      cycle,
      y: top,
      height,
      bottom,
      columns: phases.map((phase, i) => ({ phase, x: colX(i) })),
    });
    width = Math.max(width, colX(phases.length) - COL_GAP + RIGHT_ROOM);
    top += height + BAND_GAP;
  }

  const raws = linksOf(nodes, edges);
  const links = route(raws, bands, columnOf);
  return { nodes, bands, links, width, height: Math.max(top - BAND_GAP + PAD, PAD * 2) };
}

/** The step the owner most likely wants to see: the newest open one, else the newest. */
export function currentStep(steps: readonly Step[]): Step | undefined {
  const open = steps.filter((s) => s.outcome === "pending" || s.outcome === "running");
  return open[open.length - 1] ?? steps[steps.length - 1];
}
