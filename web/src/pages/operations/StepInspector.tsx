/**
 * One step opened beside the steps: what it is, how it ended and why, the steps around it, what
 * it was for and what it produced. Reading it never changes the operation.
 */
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Button, Panel, Tag } from "../../ui/kit";
import { LoadError, Loading } from "../../ui/states";
import { absolute } from "../incidents/Time";
import { between, duration } from "./OperationHeader";
import { useStep } from "./queries";
import { edgeWords, executionLook, stepLook, phaseWord, stepKindLook } from "./tone";
import styles from "./StepInspector.module.css";

type Trace = Schemas["OperationTraceDto"];
type Execution = Schemas["ExecutionDto"];

/** Who let an action run, in words. */
function authorizedBy(execution: Execution): string | null {
  const auth = execution.authorization;
  if (!auth) return null;
  if (auth.kind === "policy") {
    const rules = auth.permit?.rules?.join(", ");
    return `Policy${auth.permit ? ` version ${auth.permit.policy_version}` : ""}${rules ? ` (rules: ${rules})` : ""}`;
  }
  const where =
    auth.channel === "web"
      ? "on the web"
      : auth.channel
        ? `in ${auth.channel.replace("chat:", "")}`
        : "";
  return `You ${where}`.trim();
}

/** The steps this one links to and the steps that link to it. */
function neighbours(trace: Trace, id: string) {
  const byId = new Map(trace.steps.map((s) => [s.id, s]));
  const out = trace.edges
    .filter((e) => e.from === id)
    .map((e) => ({ words: edgeWords(e.kind), step: byId.get(e.to) }));
  const into = trace.edges
    .filter((e) => e.to === id)
    .map((e) => ({
      words: `${stepKindLook(byId.get(e.from)?.kind ?? "").label} ${edgeWords(e.kind)} it`,
      step: byId.get(e.from),
    }));
  return { out, into };
}

/** The opened step, or nothing when none is open. */
export function StepInspector({
  operationId,
  trace,
  executions,
  stepId,
  onSelect,
  onClose,
}: {
  operationId: string;
  trace: Trace;
  executions: Execution[];
  stepId: string;
  onSelect: (id: string) => void;
  onClose: () => void;
}) {
  const step = trace.steps.find((s) => s.id === stepId);
  const detail = useStep(operationId, stepId);
  if (!step) return null;
  const kind = stepKindLook(step.kind);
  const outcome = stepLook(step);
  const execution = executions.find((e) => e.step === stepId || e.approval_step === stepId);
  const { out, into } = neighbours(trace, stepId);
  const intent = detail.data?.intent as Record<string, unknown> | undefined;

  return (
    <Panel as="section" className={styles.panel} aria-labelledby="step-title">
      <div className={styles.head}>
        <h2 id="step-title" className={styles.title}>
          <Icon name={kind.icon} />
          {kind.label}
        </h2>
        <Button icon="close" aria-label="Close the step" onClick={onClose} />
      </div>
      <p className={styles.line}>
        <Tag tone={outcome.tone} icon={outcome.icon}>
          {outcome.label}
        </Tag>
        <span className={styles.soft}>
          {phaseWord(step.phase)} · Cycle {step.cycle + 1}
        </span>
      </p>
      {step.summary && <p className={styles.summary}>{step.summary}</p>}

      <dl className={styles.facts}>
        {step.started_at && (
          <div>
            <dt>Started</dt>
            <dd>{absolute(step.started_at)}</dd>
          </div>
        )}
        {step.started_at && (
          <div>
            <dt>{step.ended_at ? "Took" : "Running for"}</dt>
            <dd>{duration(between(step.started_at, step.ended_at))}</dd>
          </div>
        )}
        {detail.data?.reason && (
          <div>
            <dt>Why it ended so</dt>
            <dd>{detail.data.reason}</dd>
          </div>
        )}
        {execution && (
          <div>
            <dt>Action</dt>
            <dd>
              {execution.contract}
              <span className={styles.soft}> · {executionLook(execution.state).label}</span>
            </dd>
          </div>
        )}
        {execution && authorizedBy(execution) && (
          <div>
            <dt>Allowed by</dt>
            <dd>{authorizedBy(execution)}</dd>
          </div>
        )}
      </dl>

      {(out.length > 0 || into.length > 0) && (
        <ul className={styles.links} aria-label="Linked steps">
          {out.map(({ words, step: other }) =>
            other ? (
              <li key={`o-${other.id}`}>
                <span className={styles.soft}>It {words}</span>{" "}
                <Button variant="link" onClick={() => onSelect(other.id)}>
                  {stepKindLook(other.kind).label}
                </Button>
              </li>
            ) : null,
          )}
          {into.map(({ words, step: other }) =>
            other ? (
              <li key={`i-${other.id}`}>
                <Button variant="link" onClick={() => onSelect(other.id)}>
                  {words}
                </Button>
              </li>
            ) : null,
          )}
        </ul>
      )}

      {detail.isPending ? (
        <Loading label="Reading the step" delay={300} />
      ) : detail.isError ? (
        <LoadError error={detail.error} onRetry={() => void detail.refetch()} />
      ) : (
        <>
          {intent && Object.keys(intent).length > 0 && (
            <section aria-label="What it was for">
              <h3 className={styles.subhead}>What it was for</h3>
              <pre className={styles.pre}>{JSON.stringify(intent, null, 2)}</pre>
            </section>
          )}
          <section aria-label="What it produced">
            <h3 className={styles.subhead}>What it produced</h3>
            {detail.data.output ? (
              <pre className={styles.pre}>{detail.data.output}</pre>
            ) : (
              <p className={styles.soft}>No output recorded.</p>
            )}
          </section>
        </>
      )}
    </Panel>
  );
}
