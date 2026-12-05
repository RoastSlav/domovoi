import { describe, expect, it } from "vitest";
import type { Schemas } from "../../api/client";
import { suggestedReason } from "./answerReason";

function op(answer: Schemas["AnsweredQuestionDto"] | null): Schemas["OperationSummaryDto"] {
  return { answer } as Schemas["OperationSummaryDto"];
}

const answer = (text: string, at: string, choice: "yes" | "no" | null = null) => ({
  question: "Was this you?",
  text,
  choice,
  at,
});

describe("suggestedReason", () => {
  it("starts from the latest answer the owner gave", () => {
    const reason = suggestedReason([
      op(answer("yes i did", "2026-12-05T10:00:00Z")),
      op(answer("older", "2026-12-04T10:00:00Z")),
    ]);
    expect(reason).toBe('You answered the investigation: "yes i did"');
  });

  it("is empty with no answer, and after a No", () => {
    expect(suggestedReason([op(null)])).toBe("");
    expect(
      suggestedReason([op(answer("No, I didn't do this", "2026-12-05T10:00:00Z", "no"))]),
    ).toBe("");
  });

  it("fits the hub's limit", () => {
    expect(suggestedReason([op(answer("x".repeat(900), "2026-12-05T10:00:00Z"))]).length).toBe(500);
  });
});
