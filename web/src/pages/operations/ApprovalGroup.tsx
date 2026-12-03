/**
 * The actions waiting for the owner, together in one raised panel: said once that they need you,
 * when the window closes and why the model asks (when they share a reason), then each action
 * with its own decision. Approvals are never given from anywhere but here.
 */
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Panel, Tag } from "../../ui/kit";
import { absolute, relative } from "../incidents/Time";
import { ApprovalCard, context } from "./ApprovalCard";
import { sentenceCase } from "./tone";
import styles from "./OperationPage.module.css";

type Execution = Schemas["ExecutionDto"];
type Trace = Schemas["OperationTraceDto"];

/** The panel of waiting approvals; nothing when none wait. */
export function ApprovalGroup({
  operationId,
  paused,
  awaiting,
  trace,
  hostName,
  onDecided,
}: {
  operationId: string;
  paused: boolean;
  awaiting: Execution[];
  trace: Trace;
  hostName: (id: string) => string;
  onDecided: (step: string, decision: "approved" | "denied") => void;
}) {
  if (awaiting.length === 0) return null;
  // The earliest window is the one that matters first.
  const closes = awaiting.map((e) => e.expires_at).sort()[0]!;
  const reasons = awaiting.map((e) => context(trace, e).plan);
  const shared = reasons.every((r) => r === reasons[0]) ? reasons[0] : null;
  const many = awaiting.length > 1;

  return (
    <Panel level={2} as="section" className={styles.decision} aria-label="Needs your approval">
      <div className={styles.groupHead}>
        <p className={styles.decisionKind}>
          <Tag tone="red" icon="approval">
            Needs your approval
          </Tag>
          {many && <span className={styles.soft}>{awaiting.length} actions</span>}
          <span className={styles.window}>
            <Icon name="clock" size={14} />
            {many ? "First window closes" : "Window closes"}{" "}
            <time dateTime={closes}>{relative(closes)}</time> ({absolute(closes)})
          </span>
        </p>
        {shared && (
          <blockquote className={styles.modelText}>
            <span className={styles.modelLabel}>Why it asks (the model's words)</span>
            {sentenceCase(shared)}
          </blockquote>
        )}
      </div>
      {/* Each action is its own card inside the panel, set apart from the panel's header. */}
      <div className={styles.actionCards}>
        {awaiting.map((execution, i) => (
          <ApprovalCard
            key={execution.step}
            operationId={operationId}
            paused={paused}
            execution={execution}
            trace={trace}
            hostName={hostName}
            onDecided={onDecided}
            number={many ? `${i + 1} of ${awaiting.length}` : null}
            showWhy={!shared}
          />
        ))}
      </div>
      <p className={styles.planNote}>
        Each plan binds its skill, host, target and arguments; any change makes a new plan.
      </p>
    </Panel>
  );
}
