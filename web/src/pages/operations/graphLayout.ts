/**
 * Lays an operation's trace out as a graph: one band per cycle, one column per phase in the
 * order the phases began, the steps of a phase stacked in order, and only the links the trace
 * records (plus a step's parent when no link already joins them). Nothing is invented: steps
 * the trace does not link stay unlinked. Pure, so the layout is tested without a browser.
 */
import type { Schemas } from "../../api/client";

type Step = Schemas["TraceStepDto"];
type Edge = Schemas["TraceEdgeDto"];

/** Node and spacing sizes in graph units (CSS pixels at 100%). */
export const NODE_W = 184;
export const NODE_H = 58;
const COL_GAP = 84;
const ROW_GAP = 16;
const BAND_HEAD = 44;
const BAND_PAD = 16;
const BAND_GAP = 20;
const PAD = 16;
/** Room left of the first column for the lanes that join steps of one phase. */
const LEFT = 64;
/** How far the first lane in a column sits from it, and the spacing between lanes. */
const LANE_FIRST = 14;
const LANE_STEP = 10;
const LANE_MAX = 60;

/** A step with its place. */
export type PlacedStep = { step: Step; x: number; y: number; cycle: number };

/** A cycle's band and the phase columns inside it. */
export type Band = {
  cycle: number;
  y: number;
  height: number;
  columns: Array<{ phase: string; x: number }>;
};

/** A drawn link from an earlier step to the step that depends on it. */
export type Link = { from: string; to: string; kind: string; d: string };

/** The whole layout. */
export type Layout = {
  nodes: PlacedStep[];
  bands: Band[];
  links: Link[];
  width: number;
  height: number;
};

type Side = "left" | "right" | "top" | "bottom";
type Raw = { from: string; to: string; kind: string; a: PlacedStep; b: PlacedStep };
type Shape = "forward" | "lane" | "vertical";

/** Which way a link runs: to a later column, within one column, or up or down across columns. */
function shapeOf(a: PlacedStep, b: PlacedStep): Shape {
  if (a.x + NODE_W <= b.x) return "forward";
  if (a.x === b.x) return "lane";
  return "vertical";
}

/** The sides a link leaves `a` from and enters `b` on. */
function sidesOf(shape: Shape, a: PlacedStep, b: PlacedStep): [Side, Side] {
  if (shape === "forward") return ["right", "left"];
  if (shape === "lane") return ["left", "left"];
  return a.y <= b.y ? ["bottom", "top"] : ["top", "bottom"];
}

/**
 * Spreads the links that meet one side of one node along that side, ordered by where their
 * other end lies, so arrows never land on one point and threads cross as little as they can.
 */
function ports(raws: Raw[], shapes: Shape[]): Map<string, number> {
  const groups = new Map<string, Array<{ key: string; order: number }>>();
  raws.forEach((r, i) => {
    const [out, into] = sidesOf(shapes[i]!, r.a, r.b);
    const ends: Array<[PlacedStep, Side, PlacedStep, string]> = [
      [r.a, out, r.b, `${i}:a`],
      [r.b, into, r.a, `${i}:b`],
    ];
    for (const [node, side, other, key] of ends) {
      const group = `${node.step.id}|${side}`;
      const order = side === "left" || side === "right" ? other.y : other.x;
      groups.set(group, [...(groups.get(group) ?? []), { key, order }]);
    }
  });
  const at = new Map<string, number>();
  for (const [group, ends] of groups) {
    const side = group.split("|")[1] as Side;
    const length = side === "left" || side === "right" ? NODE_H : NODE_W;
    const margin = side === "left" || side === "right" ? 7 : 28;
    ends.sort((p, q) => p.order - q.order);
    ends.forEach((end, k) => {
      at.set(end.key, margin + ((length - 2 * margin) * (k + 1)) / (ends.length + 1));
    });
  }
  return at;
}

/** A point on a side of a node, `offset` along it. */
function point(node: PlacedStep, side: Side, offset: number): [number, number] {
  switch (side) {
    case "left":
      return [node.x, node.y + offset];
    case "right":
      return [node.x + NODE_W, node.y + offset];
    case "top":
      return [node.x + offset, node.y];
    default:
      return [node.x + offset, node.y + NODE_H];
  }
}

/** A rounded right-angled lane left of a column, from one stacked step to another. */
function lanePath(x1: number, y1: number, x2: number, y2: number, depth: number): string {
  const lx = Math.min(x1, x2) - depth;
  const r = Math.min(8, Math.abs(y2 - y1) / 2);
  const s = y2 >= y1 ? 1 : -1;
  return (
    `M${x1} ${y1}H${lx + r}Q${lx} ${y1} ${lx} ${y1 + s * r}` +
    `V${y2 - s * r}Q${lx} ${y2} ${lx + r} ${y2}H${x2}`
  );
}

/** Routes every link with spread ports and, within a column, nested lanes. */
function routeAll(raws: Raw[]): Link[] {
  const shapes = raws.map((r) => shapeOf(r.a, r.b));
  const at = ports(raws, shapes);
  // Lanes in one column nest: the shortest hugs the column, longer ones sit further out.
  const depth = new Map<number, number>();
  const byColumn = new Map<number, number[]>();
  shapes.forEach((shape, i) => {
    if (shape !== "lane") return;
    const x = raws[i]!.a.x;
    byColumn.set(x, [...(byColumn.get(x) ?? []), i]);
  });
  for (const lanes of byColumn.values()) {
    const span = (i: number) => Math.abs(raws[i]!.b.y - raws[i]!.a.y);
    lanes.sort((p, q) => span(p) - span(q));
    lanes.forEach((i, k) => depth.set(i, Math.min(LANE_MAX, LANE_FIRST + k * LANE_STEP)));
  }

  return raws.map((r, i) => {
    const shape = shapes[i]!;
    const [out, into] = sidesOf(shape, r.a, r.b);
    const [x1, y1] = point(r.a, out, at.get(`${i}:a`) ?? 0);
    const [x2, y2] = point(r.b, into, at.get(`${i}:b`) ?? 0);
    let d: string;
    if (shape === "lane") {
      d = lanePath(x1, y1, x2, y2, depth.get(i) ?? LANE_FIRST);
    } else if (shape === "forward") {
      const h = Math.max(28, (x2 - x1) / 2);
      d = `M${x1} ${y1}C${x1 + h} ${y1} ${x2 - h} ${y2} ${x2} ${y2}`;
    } else {
      const v = Math.max(28, Math.abs(y2 - y1) / 2) * (y2 >= y1 ? 1 : -1);
      d = `M${x1} ${y1}C${x1} ${y1 + v} ${x2} ${y2 - v} ${x2} ${y2}`;
    }
    return { from: r.from, to: r.to, kind: r.kind, d };
  });
}

/** Places every step and routes every link. */
export function layoutTrace(steps: readonly Step[], edges: readonly Edge[]): Layout {
  const cycles = [...new Set(steps.map((s) => s.cycle))].sort((a, b) => a - b);
  const nodes: PlacedStep[] = [];
  const bands: Band[] = [];
  let top = PAD;
  let width = 0;

  for (const cycle of cycles) {
    const inCycle = steps.filter((s) => s.cycle === cycle);
    const phases: string[] = [];
    for (const s of inCycle) {
      if (!phases.includes(s.phase)) phases.push(s.phase);
    }
    const columns = phases.map((phase, i) => ({ phase, x: LEFT + i * (NODE_W + COL_GAP) }));
    let rows = 0;
    for (const column of columns) {
      const stacked = inCycle.filter((s) => s.phase === column.phase);
      stacked.forEach((step, row) => {
        nodes.push({ step, x: column.x, y: top + BAND_HEAD + row * (NODE_H + ROW_GAP), cycle });
      });
      rows = Math.max(rows, stacked.length);
    }
    const height = BAND_HEAD + rows * (NODE_H + ROW_GAP) - ROW_GAP + BAND_PAD;
    bands.push({ cycle, y: top, height, columns });
    width = Math.max(width, LEFT + columns.length * (NODE_W + COL_GAP) - COL_GAP + PAD);
    top += height + BAND_GAP;
  }

  const byId = new Map(nodes.map((n) => [n.step.id, n]));
  const raws: Raw[] = [];
  const joined = new Set<string>();
  for (const edge of edges) {
    const later = byId.get(edge.from);
    const earlier = byId.get(edge.to);
    if (!later || !earlier) continue;
    joined.add(`${edge.to}>${edge.from}`);
    raws.push({ from: edge.to, to: edge.from, kind: edge.kind, a: earlier, b: later });
  }
  for (const node of nodes) {
    const parent = node.step.parent ? byId.get(node.step.parent) : undefined;
    if (parent && !joined.has(`${parent.step.id}>${node.step.id}`)) {
      raws.push({ from: parent.step.id, to: node.step.id, kind: "parent", a: parent, b: node });
    }
  }
  const links = routeAll(raws);

  return { nodes, bands, links, width, height: Math.max(top - BAND_GAP + PAD, PAD * 2) };
}

/** The step the owner most likely wants to see: the newest open one, else the newest. */
export function currentStep(steps: readonly Step[]): Step | undefined {
  const open = steps.filter((s) => s.outcome === "pending" || s.outcome === "running");
  return open[open.length - 1] ?? steps[steps.length - 1];
}
