/** Results the page makes itself: its own catalogue, and the question for the Operator. */
import type { LocalItem } from "./catalog";
import type { Hit } from "./hits";
import type { Scored } from "./rank";

/** A thing the page found itself. */
export function fromLocal(item: LocalItem, scored: Scored): Hit {
  return {
    key: `${item.kind}:${item.id}`,
    kind: item.kind,
    title: item.title,
    marks: scored.marks,
    meta: [item.detail],
    icon: item.icon,
    tone: item.kind === "action" ? "red" : "soft",
    to: item.to,
    score: scored.score,
  };
}

/** The hit that hands the search text to the Operator as a question. */
export function askHit(text: string): Hit {
  return {
    key: "action:ask",
    kind: "action",
    title: `Ask the Operator: ${text}`,
    marks: [],
    meta: ["Starts a chat about all your hosts"],
    icon: "operator",
    tone: "red",
    ask: text,
    score: 0,
  };
}
