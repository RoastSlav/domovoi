/**
 * What approving one execution asks of the owner, by the hub's rules: nothing more for a read or
 * write skill, the skill's name typed for a destructive one or one no longer on the host, the
 * target's name and the password for a restart, and the source and the password for a firewall
 * block (with an acknowledgement when the helper cannot vouch for what stays reachable).
 */
import type { Schemas } from "../../api/client";
import { contractName } from "./tone";

type Execution = Schemas["ExecutionDto"];

/** The confirmation an approval needs. */
export type Gate =
  | { kind: "plain" }
  | { kind: "typed"; expect: string }
  | { kind: "restart"; expect: string }
  | { kind: "block"; expect: string; unverified: { reason: string; paths: string[] } | null };

/** Whether the contract is a unit or container restart, approved with the password. */
export function isRestart(contract: string): boolean {
  return contract === "unit.restart" || contract === "container.restart";
}

/** The gate for `execution`; a block reads its source and coverage from the step's detail. */
export function gateOf(
  execution: Execution,
  containment?: Schemas["ContainmentStepDto"] | null,
): Gate {
  const args = execution.args as Record<string, unknown>;
  if (isRestart(execution.contract)) {
    const name = String(args.container ?? args.unit ?? "");
    return { kind: "restart", expect: name };
  }
  if (execution.contract === "firewall.block_source") {
    const source = containment?.source ?? String(args.source ?? "");
    const unverified =
      containment && containment.assurance !== "verified"
        ? {
            reason: containment.reason ?? "coverage could not be verified",
            paths: containment.unprotected_paths,
          }
        : null;
    return { kind: "block", expect: source, unverified };
  }
  if (execution.risk === "read" || execution.risk === "write") {
    return { kind: "plain" };
  }
  return { kind: "typed", expect: contractName(execution.contract) };
}

/** What the person has entered so far. */
export type Entered = { typed: string; password: string; acknowledged: boolean };

/** Why the approval cannot be sent yet, or nothing when it can. */
export function missing(gate: Gate, entered: Entered): string | undefined {
  if (gate.kind === "plain") return undefined;
  if (entered.typed !== gate.expect) {
    return gate.kind === "block"
      ? "Type the source exactly to confirm."
      : gate.kind === "restart"
        ? "Type the name of what restarts to confirm."
        : "Type the skill's name to confirm.";
  }
  if (gate.kind === "block" && gate.unverified && !entered.acknowledged) {
    return "Confirm that you read what stays unprotected.";
  }
  if ((gate.kind === "restart" || gate.kind === "block") && !entered.password) {
    return "Enter your password.";
  }
  return undefined;
}

/** The request body for an approval through `gate`. */
export function approveBody(
  execution: Execution,
  gate: Gate,
  entered: Entered,
): Schemas["ApproveStepRequest"] {
  return {
    plan_hash: execution.plan_hash,
    confirm_text: gate.kind === "plain" ? null : entered.typed,
    password: gate.kind === "restart" || gate.kind === "block" ? entered.password : null,
    unverified_acknowledged: gate.kind === "block" && gate.unverified ? entered.acknowledged : null,
  };
}
