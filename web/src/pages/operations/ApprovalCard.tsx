/**
 * The one approval card: exactly what would run, where, how risky it is, the plan hash being
 * approved, when the window closes and what the policy said. Model text is secondary and says
 * so. Approving asks for what the hub requires; denying is always one click.
 */
import { useState, type FormEvent } from "react";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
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

  const destructive = execution.risk === "destructive";
  return (
    <Panel
      level={2}
      as="section"
      className={`${styles.decision} ${destructive ? styles.destructive : ""}`}
      aria-labelledby={`approve-${execution.step}`}
    >
      <div className={styles.decisionTop}>
        <p className={styles.decisionKind}>
          <Tag tone="red" icon="approval">
            Needs your approval
          </Tag>
          <span className={styles.window}>
            <Icon name="clock" size={14} />
            Window closes{" "}
            <time dateTime={execution.expires_at}>{relative(execution.expires_at)}</time> (
            {absolute(execution.expires_at)})
          </span>
        </p>
        <h2 id={`approve-${execution.step}`} className={styles.decisionTitle}>
          {sentenceCase(name.replaceAll("_", " "))}
          <Tag tone={risk.tone} icon={risk.icon}>
            {risk.label}
          </Tag>
        </h2>
        {/* Where and on what, in one line: the host, the target and every argument. */}
        <p className={styles.decisionWhere}>
          <span>on</span>
          <HostName>{hostName(execution.host_id)}</HostName>
          {execution.target && (
            <>
              <span>target</span>
              <code>{execution.target}</code>
            </>
          )}
          {args.map(([key, value]) => (
            <span key={key} className={styles.arg}>
              {key} <code>{String(value)}</code>
            </span>
          ))}
        </p>
        {plan && (
          <blockquote className={styles.modelText}>
            <span className={styles.modelLabel}>Why it asks (the model's words)</span>
            {sentenceCase(plan)}
          </blockquote>
        )}
        {/* What exactly is approved: the skill and version, the plan hash, the policy. */}
        <dl className={styles.runs}>
          <div>
            <dt>Runs</dt>
            <dd>
              <code>{execution.contract}</code> v{execution.contract_version}
            </dd>
          </div>
          <div>
            <dt>Plan</dt>
            <dd className={styles.hash}>
              <code>{fullHash ? execution.plan_hash : `${execution.plan_hash.slice(0, 12)}…`}</code>
              <Button variant="link" onClick={() => setFullHash(!fullHash)}>
                {fullHash ? "Shorter" : "Full hash"}
              </Button>
            </dd>
          </div>
          <div>
            <dt>Policy</dt>
            <dd>{policy ? sentenceCase(policy) : "No policy decision; a person decides."}</dd>
          </div>
        </dl>
        <p className={styles.planNote}>
          The plan binds the skill, its host, target and arguments; any change makes a new plan.
        </p>
      </div>
      <form
        onSubmit={submit}
        aria-label={`Approve or deny ${name}`}
        className={styles.decisionBand}
      >
        {destructive && (
          <p className={styles.danger}>
            <Icon name="alert" size={14} />
            Destructive: what it removes cannot be brought back.
          </p>
        )}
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
        <div aria-live="polite">
          <Result of={approve} success="Approved. It is sent to the host next." />
          <Result of={deny} success="Denied. The operation goes on without it." />
        </div>
      </form>
    </Panel>
  );
}
