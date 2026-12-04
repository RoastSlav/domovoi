/**
 * Test data for this area, built from the golden trace fixtures the Rust tests own, so the pages
 * are tested against traces the hub really produces.
 */
import type { Schemas } from "../../api/client";
import failedVerification from "../../../../api/fixtures/operation-trace/failed-verification-new-cycle.json";
import outcomeUnknown from "../../../../api/fixtures/operation-trace/outcome-unknown-paused.json";
import questionBudget from "../../../../api/fixtures/operation-trace/question-and-budget-pause.json";
import verifiedSuccess from "../../../../api/fixtures/operation-trace/verified-success.json";
import waitingApproval from "../../../../api/fixtures/operation-trace/waiting-approval.json";

export { mockApi, renderAt } from "../incidents/testing";

type Trace = Schemas["OperationTraceDto"];

/** The golden traces by what they show. */
export const traces = {
  waiting: waitingApproval as unknown as Trace,
  success: verifiedSuccess as unknown as Trace,
  retry: failedVerification as unknown as Trace,
  unknown: outcomeUnknown as unknown as Trace,
  budget: questionBudget as unknown as Trace,
};

/** The status each golden trace is in. */
const STATUS: Record<keyof typeof traces, string> = {
  waiting: "waiting_approval",
  success: "succeeded",
  retry: "running",
  unknown: "paused",
  budget: "paused",
};

/** The host the golden traces pin. */
export const HOST_ID = "01900000-0000-7000-8000-000000000001";

/** Hosts for name lookups. */
export const hosts = [{ id: HOST_ID, name: "nas", connected: true }];

/** An operation summary for a golden trace, overridable per test. */
export function summary(
  name: keyof typeof traces,
  over: Partial<Schemas["OperationSummaryDto"]> = {},
): Schemas["OperationSummaryDto"] {
  const op = traces[name].operation;
  return {
    id: op.id,
    kind: op.kind,
    goal: op.goal,
    status: STATUS[name],
    cycle: op.cycle,
    hosts: [HOST_ID],
    incidents: op.incidents,
    waiting_for: name === "waiting" ? ["approval"] : [],
    pause_reason: op.pause_reason ?? null,
    created_at: op.created_at,
    started_at: op.started_at ?? null,
    ended_at: op.ended_at ?? null,
    updated_at: op.ended_at ?? op.started_at ?? op.created_at,
    end_reason: null,
    question: null,
    resolution: null,
    ...over,
  };
}

/** The restart the waiting trace asks a person to approve. */
export function execution(over: Partial<Schemas["ExecutionDto"]> = {}): Schemas["ExecutionDto"] {
  return {
    step: "01900000-0000-7000-8000-000000010006",
    approval_step: "01900000-0000-7000-8000-000000010005",
    contract: "skill.restart_container",
    contract_version: 1,
    host_id: HOST_ID,
    check: "container.down",
    target: "plex",
    args: { container: "plex" },
    state: "awaiting_approval",
    plan_hash: "a1b2c3d4e5f6".padEnd(64, "0"),
    risk: "write",
    confirm_required: false,
    expires_at: new Date(Date.now() + 6 * 3600_000).toISOString(),
    approved_by: null,
    approved_at: null,
    reason: null,
    authorization: null,
    ...over,
  };
}

/** A full operation detail for a golden trace. */
export function detail(
  name: keyof typeof traces,
  over: {
    operation?: Partial<Schemas["OperationSummaryDto"]>;
    executions?: Schemas["ExecutionDto"][];
  } = {},
): Schemas["OperationDetailDto"] {
  const trace = traces[name];
  return {
    as_of_seq: trace.as_of_seq,
    operation: summary(name, over.operation),
    trace,
    executions: over.executions ?? (name === "waiting" ? [execution()] : []),
  };
}
