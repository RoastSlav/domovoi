import { describe, expect, it } from "vitest";
import { NODE_W, currentStep, layoutTrace } from "./graphLayout";
import { traces } from "./testing";

describe("the operation graph layout", () => {
  it("gives every step a place and keeps steps from overlapping", () => {
    for (const trace of Object.values(traces)) {
      const layout = layoutTrace(trace.steps, trace.edges);
      expect(layout.nodes).toHaveLength(trace.steps.length);
      const spots = new Set(layout.nodes.map((n) => `${n.x},${n.y}`));
      expect(spots.size).toBe(layout.nodes.length);
    }
  });

  it("draws one band per cycle, in order", () => {
    const layout = layoutTrace(traces.retry.steps, traces.retry.edges);
    expect(layout.bands.map((b) => b.cycle)).toEqual([0, 1]);
    const [first, second] = layout.bands;
    expect(second!.y).toBeGreaterThan(first!.y + first!.height - 1);
  });

  it("puts phases in the order they began, left to right", () => {
    const layout = layoutTrace(traces.success.steps, traces.success.edges);
    expect(layout.bands[0]!.columns.map((c) => c.phase)).toEqual(["diagnose", "fix", "verify"]);
  });

  it("stacks the steps of one phase in one column", () => {
    const layout = layoutTrace(traces.waiting.steps, traces.waiting.edges);
    const fix = layout.nodes.filter((n) => n.step.phase === "fix");
    expect(new Set(fix.map((n) => n.x)).size).toBe(1);
    expect(fix.map((n) => n.y)).toEqual([...fix.map((n) => n.y)].sort((a, b) => a - b));
  });

  it("draws only the links the trace records, from the earlier step to the later", () => {
    const layout = layoutTrace(traces.retry.steps, traces.retry.edges);
    expect(layout.links).toHaveLength(traces.retry.edges.length);
    const retry = layout.links.find((l) => l.kind === "retry_of");
    expect(retry?.from.endsWith("030003")).toBe(true);
    expect(retry?.to.endsWith("030007")).toBe(true);
  });

  it("is wide enough for every column", () => {
    const layout = layoutTrace(traces.budget.steps, traces.budget.edges);
    const right = Math.max(...layout.nodes.map((n) => n.x + NODE_W));
    expect(layout.width).toBeGreaterThanOrEqual(right);
  });

  it("points at the newest open step, or the newest step when nothing is open", () => {
    expect(currentStep(traces.waiting.steps)?.id.endsWith("010006")).toBe(true);
    expect(currentStep(traces.success.steps)?.id.endsWith("020005")).toBe(true);
  });
});
