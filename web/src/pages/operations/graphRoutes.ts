/**
 * Routes the graph's links at right angles, each on its own track, so no link runs through a
 * step and no two lie on top of each other:
 *
 * - to the next column: out of the step's right side, turning in the gap between the columns;
 * - past a column, or back to an earlier one: out to the right, down to a channel under the
 *   band's steps, along it, then up the lane beside the target's column;
 * - to a later cycle: out to the right, down into the gap between the bands, then down the lane
 *   beside the target's column;
 * - within one column: out of the left side and down the lane beside it.
 *
 * Every link enters its step from the left. Pure; the layout calls it once its places are set.
 */
import type { Band, Link, PlacedStep } from "./graphLayout";
import { BAND_GAP, CHANNEL_FIRST, CHANNEL_STEP, NODE_H, NODE_W } from "./graphSizes";

/** A link to route: from the earlier step `a` to the later step `b`. */
export type Raw = {
  from: string;
  to: string;
  kind: string;
  kinds: string[];
  a: PlacedStep;
  b: PlacedStep;
};

type Shape = "next" | "lane" | "channel" | "cross";

/** Where turns to the next column start, and their spacing (from the left column's edge). */
const TURN_FIRST = 22;
const TURN_STEP = 8;
/** Where the lanes beside a column start, and their spacing (leftwards from the column). */
const LANE_FIRST = 12;
const LANE_STEP = 7;
const LANE_MAX = 4;
/** Corner radius. */
const R = 8;

/** A path through `points` at right angles, its corners rounded. */
export function orthogonal(points: Array<[number, number]>): string {
  const clean = points.filter(
    (p, i) => i === 0 || p[0] !== points[i - 1]![0] || p[1] !== points[i - 1]![1],
  );
  let d = `M${clean[0]![0]} ${clean[0]![1]}`;
  for (let i = 1; i < clean.length - 1; i++) {
    const [px, py] = clean[i - 1]!;
    const [x, y] = clean[i]!;
    const [nx, ny] = clean[i + 1]!;
    const into = Math.min(R, Math.hypot(x - px, y - py) / 2);
    const out = Math.min(R, Math.hypot(nx - x, ny - y) / 2);
    const r = Math.min(into, out);
    const ax = x - Math.sign(x - px) * r;
    const ay = y - Math.sign(y - py) * r;
    const bx = x + Math.sign(nx - x) * r;
    const by = y + Math.sign(ny - y) * r;
    d += `L${ax} ${ay}Q${x} ${y} ${bx} ${by}`;
  }
  const last = clean[clean.length - 1]!;
  return `${d}L${last[0]} ${last[1]}`;
}

/** Spreads ends meeting one side of one step along it, ordered by where their other end lies. */
function spread(ends: Array<{ key: string; node: PlacedStep; side: string; order: number }>) {
  const groups = new Map<string, typeof ends>();
  for (const e of ends) {
    const g = `${e.node.step.id}|${e.side}`;
    groups.set(g, [...(groups.get(g) ?? []), e]);
  }
  const at = new Map<string, number>();
  for (const group of groups.values()) {
    group.sort((p, q) => p.order - q.order);
    group.forEach((e, k) => at.set(e.key, 10 + ((NODE_H - 20) * (k + 1)) / (group.length + 1)));
  }
  return at;
}

/** Counts uses of a track and hands out the next offset. */
function counter() {
  const used = new Map<string, number>();
  return (key: string) => {
    const k = used.get(key) ?? 0;
    used.set(key, k + 1);
    return k;
  };
}

/** Routes every link. `columnOf` gives a step's column within its band. */
export function route(raws: Raw[], bands: Band[], columnOf: (n: PlacedStep) => number): Link[] {
  const shapes: Shape[] = raws.map((r) => {
    if (r.a.cycle !== r.b.cycle) return "cross";
    const gap = columnOf(r.b) - columnOf(r.a);
    return gap === 0 ? "lane" : gap === 1 ? "next" : "channel";
  });
  const ends = raws.flatMap((r, i) => [
    { key: `${i}a`, node: r.a, side: shapes[i] === "lane" ? "left" : "right", order: r.b.y },
    { key: `${i}b`, node: r.b, side: "left", order: r.a.y },
  ]);
  const at = spread(ends);
  const turn = counter();
  const lane = counter();
  const channel = counter();
  const crossing = counter();
  const bandOf = (n: PlacedStep) => bands.find((b) => b.cycle === n.cycle)!;
  const laneX = (b: PlacedStep) =>
    b.x - LANE_FIRST - Math.min(LANE_MAX - 1, lane(`${b.cycle}|${b.x}`)) * LANE_STEP;
  const turnX = (a: PlacedStep) =>
    a.x + NODE_W + TURN_FIRST + Math.min(6, turn(`${a.cycle}|${a.x}`)) * TURN_STEP;

  return raws.map((r, i) => {
    const shape = shapes[i]!;
    const y1 = r.a.y + (at.get(`${i}a`) ?? NODE_H / 2);
    const y2 = r.b.y + (at.get(`${i}b`) ?? NODE_H / 2);
    const end: [number, number] = [r.b.x, y2];
    let points: Array<[number, number]>;
    if (shape === "lane") {
      const x = laneX(r.b);
      points = [[r.a.x, y1], [x, y1], [x, y2], end];
    } else if (shape === "next") {
      const x = turnX(r.a);
      points = [[r.a.x + NODE_W, y1], [x, y1], [x, y2], end];
    } else {
      const band = bandOf(r.a);
      const below =
        shape === "channel"
          ? band.bottom + CHANNEL_FIRST + channel(`${band.cycle}`) * CHANNEL_STEP
          : band.y + band.height + BAND_GAP / 2 - 6 + Math.min(3, crossing("x")) * 5;
      const x = turnX(r.a);
      const into = laneX(r.b);
      points = [[r.a.x + NODE_W, y1], [x, y1], [x, below], [into, below], [into, y2], end];
    }
    return { from: r.from, to: r.to, kind: r.kind, kinds: r.kinds, d: orthogonal(points) };
  });
}
