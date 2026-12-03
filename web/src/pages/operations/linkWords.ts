/** Words for the links between steps and for the phases of an operation. */

/** How a link between two steps reads, from the later step to the earlier one. */
export function edgeWords(kind: string): string {
  switch (kind) {
    case "depends_on":
      return "waits for";
    case "caused_by":
      return "follows from";
    case "verifies":
      return "checks";
    case "retry_of":
      return "retries";
    case "answers":
      return "answers";
    default:
      return kind.replaceAll("_", " ");
  }
}

/** How a thread in the graph reads, along its arrow from the earlier step to the later one. */
export function linkWords(kind: string): string {
  switch (kind) {
    case "depends_on":
      return "needed before";
    case "caused_by":
      return "led to";
    case "verifies":
      return "checked by";
    case "retry_of":
      return "retried as";
    case "answers":
      return "answered by";
    case "parent":
      return "followed by";
    default:
      return kind.replaceAll("_", " ");
  }
}

/** A phase label in plain words, such as "Diagnose". */
export function phaseWord(phase: string): string {
  const words: Record<string, string> = {
    diagnose: "Diagnose",
    ask: "Ask",
    tell: "Tell",
    fix: "Fix",
    verify: "Verify",
    wrap_up: "Wrap up",
  };
  return words[phase] ?? phase.charAt(0).toUpperCase() + phase.slice(1).replaceAll("_", " ");
}
