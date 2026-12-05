/** The reason the Dismiss form starts from: what the owner already said to the investigation. */
import type { Schemas } from "../../api/client";

/** The most the hub keeps of a dismissal's reason, in characters. */
const REASON_MAX = 500;

/**
 * The newest answer a person gave to a question of one of these operations (newest first), as a
 * reason to edit. "No, I didn't do this" says the opposite of a dismissal, so it suggests nothing.
 */
export function suggestedReason(operations: Schemas["OperationSummaryDto"][]): string {
  const answers = operations
    .map((operation) => operation.answer)
    .filter((answer): answer is Schemas["AnsweredQuestionDto"] => Boolean(answer))
    .sort((a, b) => b.at.localeCompare(a.at));
  const latest = answers[0];
  if (!latest || latest.choice === "no") return "";
  const head = 'You answered the investigation: "';
  return `${head}${latest.text.trim().slice(0, REASON_MAX - head.length - 1)}"`;
}
