/**
 * One operation: what it waits for first, then its steps as a graph or timeline, what it
 * learned and earlier work like it; the opened step, budgets and actions sit beside them.
 */
import { useState, useSyncExternalStore } from "react";
import { useParams, useSearchParams } from "react-router";
import { Collapse } from "../../ui/Collapse";
import { LoadError, Loading } from "../../ui/states";
import { ApprovalGroup } from "./ApprovalGroup";
import { ConfirmArea } from "./ConfirmQuestion";
import { DecidedNote, QuestionCard, UnknownCard } from "./DecisionCards";
import { OperationHeader } from "./OperationHeader";
import { SimilarSection, SummarySection } from "./OperationLearned";
import { ActionsPanel, BudgetsPanel } from "./OperationSide";
import { useHostName, useOperation, useOperationCommands } from "./queries";
import { StepInspector } from "./StepInspector";
import { StepsSection } from "./StepsSection";
import { operationDone, withWaitingTurns } from "./tone";
import styles from "./OperationPage.module.css";

const ONE_COLUMN = "(max-width: 1099px)";

/** Whether the page is one column, so the side panels fall below the steps. */
function useOneColumn(): boolean {
  return useSyncExternalStore(
    (change) => {
      const query = window.matchMedia?.(ONE_COLUMN);
      query?.addEventListener("change", change);
      return () => query?.removeEventListener("change", change);
    },
    () => window.matchMedia?.(ONE_COLUMN).matches ?? false,
    () => false,
  );
}

/** Shows an operation and the decisions it waits on. */
export function OperationPage() {
  const { id = "" } = useParams();
  const [params, setParams] = useSearchParams();
  const query = useOperation(id);
  const hostName = useHostName();
  const { answer } = useOperationCommands(id);
  const oneColumn = useOneColumn();
  const selected = params.get("step");
  // The step last opened stays drawn while its panel closes, so closing glides too.
  const [lastOpen, setLastOpen] = useState(selected);
  // Actions decided on this page, shown as their outcome where their card was.
  const [decided, setDecided] = useState<Record<string, "approved" | "denied">>({});
  if (selected && selected !== lastOpen) setLastOpen(selected);
  const select = (step: string | null) => {
    const next = new URLSearchParams(params);
    if (step) next.set("step", step);
    else next.delete("step");
    setParams(next, { replace: true });
  };

  if (query.isPending) {
    return <Loading label="Loading the operation" />;
  }
  if (query.isError) {
    return <LoadError error={query.error} onRetry={() => void query.refetch()} />;
  }

  const detail = query.data;
  const { operation, executions } = detail;
  const trace = withWaitingTurns(detail.trace);
  const finished = operationDone(operation.status);
  const paused = operation.status === "paused";
  const awaiting = executions.filter((e) => e.state === "awaiting_approval");
  const unknownStep =
    paused && operation.pause_reason?.type === "outcome_unknown"
      ? operation.pause_reason.step
      : null;
  const open = selected && trace.steps.some((s) => s.id === selected) ? selected : null;

  // In one column the opened step follows the steps directly, not below every side panel.
  const shown = open ?? (lastOpen && trace.steps.some((s) => s.id === lastOpen) ? lastOpen : null);
  const inspector = (
    <div className={styles.inspector}>
      <Collapse open={open !== null}>
        {shown && (
          <div className={styles.inspectorInner}>
            <StepInspector
              key={shown}
              operationId={operation.id}
              trace={trace}
              executions={executions}
              stepId={shown}
              onSelect={select}
              onClose={() => select(null)}
            />
          </div>
        )}
      </Collapse>
    </div>
  );

  return (
    <article className={styles.page} aria-labelledby="operation-title">
      <div className={styles.main}>
        <OperationHeader detail={detail} hostName={hostName} />
        <ApprovalGroup
          operationId={operation.id}
          paused={paused}
          awaiting={awaiting}
          trace={trace}
          hostName={hostName}
          onDecided={(step, decision) => setDecided((d) => ({ ...d, [step]: decision }))}
        />
        {executions
          .filter((e) => decided[e.step] && e.state !== "awaiting_approval")
          .map((e) => (
            <DecidedNote
              key={e.step}
              execution={e}
              decision={decided[e.step]!}
              hostName={hostName}
              onDismiss={() =>
                setDecided((d) =>
                  Object.fromEntries(Object.entries(d).filter(([k]) => k !== e.step)),
                )
              }
            />
          ))}
        {operation.question && !operation.question.confirm && (
          <QuestionCard operationId={operation.id} paused={paused} question={operation.question} />
        )}
        <ConfirmArea
          paused={paused}
          question={operation.question?.confirm ? operation.question : null}
          answered={operation.answer}
          answer={answer}
        />
        {unknownStep && (
          <UnknownCard
            operationId={operation.id}
            step={unknownStep}
            summary={trace.steps.find((s) => s.id === unknownStep)?.summary}
          />
        )}
        <StepsSection trace={trace} finished={finished} selected={open} onSelect={select} />
        {oneColumn && inspector}
        <SummarySection operationId={operation.id} finished={finished} />
        <SimilarSection operationId={operation.id} />
      </div>
      <aside className={styles.side} aria-label="Step, budgets and actions">
        {!oneColumn && inspector}
        <BudgetsPanel budgets={trace.operation.budgets} />
        <ActionsPanel executions={executions} hostName={hostName} onOpen={select} />
      </aside>
    </article>
  );
}
