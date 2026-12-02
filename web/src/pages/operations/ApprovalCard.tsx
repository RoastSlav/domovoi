/**
 * The one approval card: exactly what would run, where, how risky it is, the plan hash being
 * approved, when the window closes and what the policy said. Model text is secondary and says
 * so. Approving asks for what the hub requires; denying is always one click.
 */
import { useState, type FormEvent } from "react";
import type { Schemas } from "../../api/client";
import { HostName, Panel, Tag } from "../../ui/kit";
import { absolute, relative } from "../incidents/Time";
import { Result } from "../incidents/Result";
import { Button } from "../../ui/kit";
import { ApproveFields } from "./ApproveFields";
import { approveBody, gateOf, missing, type Entered } from "./approvalGate";
import { useOperationCommands, useStep } from "./queries";
import { contractName, riskLook, sentenceCase } from "./tone";
import styles from "./OperationPage.module.css";

type Execution = Schemas["ExecutionDto"];
type Trace = Schemas["OperationTraceDto"];

/** The summaries of the plan that proposed `execution` and the policy decision about it. */
function context(trace: Trace, execution: Execution) {
  const kindOf = new Map(trace.steps.map((s) => [s.id, s]));
  let plan: string | null = null;
  let policy: string | null = null;
  for (const edge of trace.edges) {
    if (edge.from === execution.step && edge.kind === "caused_by") {
      plan = kindOf.get(edge.to)?.summary ?? plan;
    }
    if (edge.to === execution.step && kindOf.get(edge.from)?.kind === "policy_decision") {
      policy = kindOf.get(edge.from)?.summary ?? policy;
    }
  }
  return { plan, policy };
}

/** One execution waiting for a decision. */
export function ApprovalCard({
  operationId,
  paused,
  execution,
  trace,
  hostName,
  onDecided,
}: {
  operationId: string;
  paused: boolean;
  execution: Execution;
  trace: Trace;
  hostName: (id: string) => string;
  /** Called once the hub accepted the decision; the card then makes way for its outcome. */
  onDecided: (step: string, decision: "approved" | "denied") => void;
}) {
  const { approve, deny } = useOperationCommands(operationId);
  const isBlock = execution.contract === "firewall.block_source";
  const step = useStep(operationId, isBlock ? execution.step : null);
  const gate = gateOf(execution, step.data?.containment);
  const [entered, setEntered] = useState<Entered>({ typed: "", password: "", acknowledged: false });
  const [fullHash, setFullHash] = useState(false);
  const risk = riskLook(execution.risk);
  const { plan, policy } = context(trace, execution);
  const args = Object.entries(execution.args as Record<string, unknown>);
  const name = contractName(execution.contract);
  const blocked = paused
    ? "Resume the operation before approving."
    : isBlock && step.isPending
      ? "Reading the block's details…"
      : missing(gate, entered);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (blocked) return;
    deny.reset();
    approve.mutate(
      { step: execution.step, body: approveBody(execution, gate, entered) },
      { onSuccess: () => onDecided(execution.step, "approved") },
    );
  };

  return (
    <Panel
      level={2}
      as="section"
      className={styles.decision}
      aria-labelledby={`approve-${execution.step}`}
    >
      <p className={styles.decisionKind}>
        <Tag tone="red" icon="approval">
          Needs your approval
        </Tag>
        <span className={styles.soft}>
          Window closes{" "}
          <time dateTime={execution.expires_at}>{relative(execution.expires_at)}</time> (
          {absolute(execution.expires_at)})
        </span>
      </p>
      <h2 id={`approve-${execution.step}`} className={styles.decisionTitle}>
        Approve: {sentenceCase(name.replaceAll("_", " "))}
        {execution.target && <code>{execution.target}</code>} on{" "}
        <HostName>{hostName(execution.host_id)}</HostName>
      </h2>
      <dl className={styles.facts}>
        <div>
          <dt>Action</dt>
          <dd>
            {execution.contract} <span className={styles.soft}>v{execution.contract_version}</span>
          </dd>
        </div>
        <div>
          <dt>Target</dt>
          <dd>{execution.target ?? "None"}</dd>
        </div>
        <div>
          <dt>Arguments</dt>
          <dd>
            {args.length === 0 ? (
              "None"
            ) : (
              <ul className={styles.args}>
                {args.map(([key, value]) => (
                  <li key={key}>
                    <span className={styles.soft}>{key}</span> <code>{String(value)}</code>
                  </li>
                ))}
              </ul>
            )}
          </dd>
        </div>
        <div>
          <dt>Risk</dt>
          <dd>
            <Tag tone={risk.tone} icon={risk.icon}>
              {risk.label}
            </Tag>
          </dd>
        </div>
        <div>
          <dt>Plan</dt>
          <dd className={styles.hash}>
            <code>{fullHash ? execution.plan_hash : `${execution.plan_hash.slice(0, 12)}…`}</code>
            <Button variant="link" onClick={() => setFullHash(!fullHash)}>
              {fullHash ? "Shorter" : "Full hash"}
            </Button>
            <small className={styles.soft}>
              Binds the skill, its host, target and arguments. Any change makes a new plan.
            </small>
          </dd>
        </div>
        <div>
          <dt>Policy</dt>
          <dd>{policy ? sentenceCase(policy) : "No policy decision; a person decides."}</dd>
        </div>
      </dl>
      {plan && (
        <blockquote className={styles.modelText}>
          <span className={styles.modelLabel}>The model's reason</span>
          {sentenceCase(plan)}
        </blockquote>
      )}
      <form onSubmit={submit} aria-label={`Approve or deny ${name}`}>
        <ApproveFields gate={gate} entered={entered} onChange={setEntered} />
        <div className={styles.formActions}>
          <Button
            type="submit"
            variant="primary"
            icon="approval"
            disabledReason={approve.isPending ? "Approving…" : blocked}
          >
            Approve
          </Button>
          <Button
            icon="close"
            onClick={() => {
              approve.reset();
              deny.mutate(execution.step, {
                onSuccess: () => onDecided(execution.step, "denied"),
              });
            }}
            disabledReason={deny.isPending ? "Denying…" : undefined}
          >
            Deny
          </Button>
        </div>
      </form>
      <div aria-live="polite">
        <Result of={approve} success="Approved. It is sent to the host next." />
        <Result of={deny} success="Denied. The operation goes on without it." />
      </div>
    </Panel>
  );
}
