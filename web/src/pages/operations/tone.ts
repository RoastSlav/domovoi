/**
 * Words, tones and icons for everything about operations: their status, why they paused, their
 * steps and outcomes, the links between steps, risk and budgets. Every page that shows an
 * operation reads them from here, so a state always looks the same.
 */
import type { Schemas } from "../../api/client";
import type { IconName } from "../../ui/icons";
import type { Tone } from "../../ui/Stitch";

/** How one state is drawn: a word, a tone and an icon. */
export type Look = { label: string; tone: Tone; icon: IconName };

type Pause = Schemas["PauseReasonDto"] | null | undefined;

const BUDGET_WORDS: Record<string, string> = {
  model_turns: "model turns",
  evidence_requests: "evidence requests",
  executions: "actions",
  cycles: "cycles",
  wall_time: "time",
  wall_seconds: "time",
  tokens: "tokens",
  cost: "cost",
  cost_micros: "cost",
};

/** A budget's name in plain words, such as "model turns". */
export function budgetWord(kind: string): string {
  return BUDGET_WORDS[kind] ?? kind.replaceAll("_", " ");
}

/** Why an operation paused, as a short sentence. */
export function pauseWords(reason: Pause): string {
  switch (reason?.type) {
    case "budget":
      return reason.exhausted
        ? `Its ${budgetWord(reason.exhausted)} budget is spent`
        : "A budget is spent";
    case "outcome_unknown":
      return "An action may have run; nobody knows";
    case "manual":
      return "Paused by you";
    case "error":
      return reason.message ?? "Stopped by an error";
    default:
      return "Paused";
  }
}

/** An operation's status. */
export function operationLook(status: string): Look {
  switch (status) {
    case "queued":
      return { label: "Queued", tone: "soft", icon: "clock" };
    case "running":
      return { label: "Running", tone: "blue", icon: "running" };
    case "waiting_approval":
      return { label: "Waiting approval", tone: "red", icon: "approval" };
    case "waiting_user":
      return { label: "Waiting for your answer", tone: "red", icon: "question" };
    case "waiting_agent":
      return { label: "Waiting for the agent", tone: "blue", icon: "hosts" };
    case "waiting_timer":
      return { label: "Waiting", tone: "blue", icon: "clock" };
    case "paused":
      return { label: "Paused", tone: "ochre", icon: "pause" };
    case "succeeded":
      return { label: "Succeeded", tone: "sage", icon: "ok" };
    case "failed":
      return { label: "Failed", tone: "red", icon: "alert" };
    case "escalated":
      return { label: "Handed to you", tone: "ochre", icon: "alert" };
    case "cancelled":
      return { label: "Cancelled", tone: "soft", icon: "close" };
    default:
      return { label: status, tone: "soft", icon: "info" };
  }
}

/** Whether an operation has finished. */
export function operationDone(status: string): boolean {
  return ["succeeded", "failed", "escalated", "cancelled"].includes(status);
}

/**
 * Whether the operation waits on the owner: an approval, an answer, or a pause only a person can
 * lift (an unknown outcome, a spent budget, or their own pause).
 */
export function waitsOnYou(operation: { status: string }): boolean {
  return ["waiting_approval", "waiting_user", "paused"].includes(operation.status);
}

/** What a step kind is called and drawn with. */
export function stepKindLook(kind: string): { label: string; icon: IconName } {
  switch (kind) {
    case "reasoning_turn":
      return { label: "Model turn", icon: "operator" };
    case "evidence_request":
      return { label: "Read evidence", icon: "search" };
    case "assessment":
      return { label: "Assessment", icon: "gauge" };
    case "plan":
      return { label: "Plan", icon: "plan" };
    case "policy_decision":
      return { label: "Policy decision", icon: "policy" };
    case "approval":
      return { label: "Approval", icon: "approval" };
    case "execution":
      return { label: "Action", icon: "play" };
    case "verification":
      return { label: "Verification", icon: "verified" };
    case "notification":
      return { label: "Notification", icon: "bell" };
    case "question":
      return { label: "Question", icon: "question" };
    case "note":
      return { label: "Note", icon: "note" };
    default:
      return { label: kind.replaceAll("_", " "), icon: "info" };
  }
}

/** A step's outcome so far. */
export function outcomeLook(outcome: string): Look {
  switch (outcome) {
    case "pending":
      return { label: "Waiting", tone: "blue", icon: "clock" };
    case "running":
      return { label: "Running", tone: "blue", icon: "running" };
    case "succeeded":
      return { label: "Done", tone: "sage", icon: "ok" };
    case "failed":
      return { label: "Failed", tone: "red", icon: "alert" };
    case "refused":
      return { label: "Refused", tone: "red", icon: "stop" };
    case "not_run":
      return { label: "Not run", tone: "soft", icon: "close" };
    case "unavailable":
      return { label: "Unavailable", tone: "ochre", icon: "alert" };
    case "outcome_unknown":
      return { label: "Outcome unknown", tone: "ochre", icon: "question" };
    case "skipped":
      return { label: "Skipped", tone: "soft", icon: "chevron" };
    case "cancelled":
      return { label: "Cancelled", tone: "soft", icon: "close" };
    default:
      return { label: outcome.replaceAll("_", " "), tone: "soft", icon: "info" };
  }
}

/** A step's look: like its outcome, except that an approval or question still open waits on you. */
export function stepLook(step: { kind: string; outcome: string }): Look {
  if (step.outcome === "pending" && (step.kind === "approval" || step.kind === "question")) {
    return {
      label: "Waits for you",
      tone: "red",
      icon: step.kind === "approval" ? "approval" : "question",
    };
  }
  return outcomeLook(step.outcome);
}

/**
 * The trace as the page shows it. While the operation waits out a timer, its open model turn has
 * not reached the model yet (it waits for a free run or a retry), so it shows as waiting, not
 * running.
 */
export function withWaitingTurns<
  T extends {
    operation: { waiting_for: string[] };
    steps: { kind: string; outcome: string }[];
  },
>(trace: T): T {
  if (!trace.operation.waiting_for.includes("timer")) return trace;
  return {
    ...trace,
    steps: trace.steps.map((step) =>
      step.kind === "reasoning_turn" && step.outcome === "running"
        ? { ...step, outcome: "pending" }
        : step,
    ),
  };
}

/** Text from the hub as a sentence: its first letter capitalised. */
export function sentenceCase(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** Whether a step is still open: waiting or running. */
export function stepOpen(outcome: string): boolean {
  return outcome === "pending" || outcome === "running";
}

/** How risky an action is, from the host's current skills; null means the skill is gone. */
export function riskLook(risk: string | null | undefined): Look {
  switch (risk) {
    case "read":
      return { label: "Reads only", tone: "sage", icon: "search" };
    case "write":
      return { label: "Changes the host", tone: "ochre", icon: "alert" };
    case "destructive":
      return { label: "Destructive", tone: "red", icon: "alert" };
    default:
      return { label: "Risk unknown: not on the host now", tone: "red", icon: "question" };
  }
}

/** An execution's derived state. */
export function executionLook(state: string): Look {
  switch (state) {
    case "proposed":
      return { label: "Proposed", tone: "soft", icon: "plan" };
    case "awaiting_approval":
      return { label: "Waiting approval", tone: "red", icon: "approval" };
    case "authorized":
      return { label: "Approved, not sent yet", tone: "blue", icon: "personCheck" };
    case "dispatched":
      return { label: "Sent to the host", tone: "blue", icon: "running" };
    default:
      return outcomeLook(state);
  }
}

/** A contract's short name: the skill name for a skill, the contract itself otherwise. */
export function contractName(contract: string): string {
  return contract.startsWith("skill.") ? contract.slice("skill.".length) : contract;
}

export { edgeWords, linkWords, phaseWord } from "./linkWords";
