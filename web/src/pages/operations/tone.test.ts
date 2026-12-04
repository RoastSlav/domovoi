import { describe, expect, it } from "vitest";
import { withWaitingTurns } from "./tone";

function trace(waiting_for: string[]) {
  return {
    operation: { waiting_for },
    steps: [
      { kind: "reasoning_turn", outcome: "not_run" },
      { kind: "notification", outcome: "succeeded" },
      { kind: "reasoning_turn", outcome: "running" },
    ],
  };
}

describe("withWaitingTurns", () => {
  it("shows a model turn as waiting while the operation waits for a run", () => {
    expect(withWaitingTurns(trace(["timer"])).steps.map((s) => s.outcome)).toEqual([
      "not_run",
      "succeeded",
      "pending",
    ]);
  });

  it("leaves a turn that is really running alone", () => {
    const running = trace([]);
    expect(withWaitingTurns(running)).toBe(running);
  });
});
