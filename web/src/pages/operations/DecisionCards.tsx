/**
 * The other two things an operation can wait on a person for: an answer to its question, and a
 * person's word that they looked at a host after an action whose outcome nobody knows.
 */
import { useState, type FormEvent } from "react";
import type { Schemas } from "../../api/client";
import { localizeTimes } from "../../ui/localTimes";
import { Icon } from "../../ui/icons";
import { Button, HostName, Panel, StatusText, Tag } from "../../ui/kit";
import { Result } from "../incidents/Result";
import { absolute, relative } from "../incidents/Time";
import { useOperationCommands } from "./queries";
import { contractName, executionLook } from "./tone";
import styles from "./OperationPage.module.css";

/** The operation's open question with an answer box. */
export function QuestionCard({
  operationId,
  paused,
  question,
}: {
  operationId: string;
  paused: boolean;
  question: Schemas["PendingQuestionDto"];
}) {
  const { answer } = useOperationCommands(operationId);
  const [text, setText] = useState("");
  const blocked = paused
    ? "Resume the operation before answering."
    : text.trim().length === 0
      ? "Write an answer first."
      : undefined;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (blocked) return;
    answer.mutate({ step: question.step, text: text.trim() }, { onSuccess: () => setText("") });
  };

  return (
    <Panel
      level={2}
      as="section"
      className={`${styles.decision} ${styles.ask}`}
      aria-labelledby="question-title"
    >
      <p className={styles.decisionKind}>
        <Tag tone="red" icon="question">
          Asks you
        </Tag>
        <span className={styles.soft}>
          Goes on without an answer{" "}
          <time dateTime={question.expires_at}>{relative(question.expires_at)}</time> (
          {absolute(question.expires_at)})
        </span>
      </p>
      <h2 id="question-title" className={styles.decisionTitle}>
        {question.text}
      </h2>
      <form onSubmit={submit} className={styles.answer} aria-label="Answer the question">
        <label className={styles.field}>
          <span>Your answer</span>
          <textarea
            rows={3}
            maxLength={2000}
            value={text}
            onChange={(e) => setText(e.target.value)}
          />
          <small>The model reads your answer as information, never as an instruction to act.</small>
        </label>
        <div className={styles.formActions}>
          <Button
            type="submit"
            variant="primary"
            icon="send"
            disabledReason={answer.isPending ? "Sending…" : blocked}
          >
            Answer
          </Button>
        </div>
      </form>
      <div aria-live="polite">
        <Result of={answer} success="Answered. The operation goes on with it." />
      </div>
    </Panel>
  );
}

/**
 * An action may have run and nobody knows. The person checks the host and records that; it does
 * not change the outcome and does not resume the operation.
 */
export function UnknownCard({
  operationId,
  step,
  summary,
}: {
  operationId: string;
  step: string;
  summary: string | null | undefined;
}) {
  const { resolveUnknown } = useOperationCommands(operationId);
  const [note, setNote] = useState("");
  const [password, setPassword] = useState("");
  const blocked =
    note.trim().length === 0
      ? "Write what you found on the host."
      : !password
        ? "Enter your password."
        : undefined;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (blocked) return;
    resolveUnknown.mutate({ step, body: { note: note.trim(), password } });
  };

  return (
    <Panel
      level={2}
      as="section"
      className={`${styles.decision} ${styles.ask}`}
      aria-labelledby="unknown-title"
    >
      <p className={styles.decisionKind}>
        <Tag tone="ochre" icon="question">
          Outcome unknown
        </Tag>
      </p>
      <h2 id="unknown-title" className={styles.decisionTitle}>
        An action may have run, and nobody knows whether it did
      </h2>
      <p className={styles.soft}>
        {summary ? `${localizeTimes(summary)}. ` : ""}Look at the host yourself. Recording what you
        found lets policy run actions on this step again; it does not mark the action done or
        failed, and the operation stays paused until you resume it.
      </p>
      <form
        onSubmit={submit}
        className={styles.answer}
        aria-label="Record that you checked the host"
      >
        <label className={styles.field}>
          <span>What did you find on the host?</span>
          <textarea
            rows={2}
            maxLength={280}
            value={note}
            onChange={(e) => setNote(e.target.value)}
          />
        </label>
        <label className={styles.field}>
          <span>Your password</span>
          <input
            type="password"
            autoComplete="current-password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
          />
        </label>
        <div className={styles.formActions}>
          <Button
            type="submit"
            variant="primary"
            icon="personCheck"
            disabledReason={resolveUnknown.isPending ? "Recording…" : blocked}
          >
            I checked the host
          </Button>
        </div>
      </form>
      <div aria-live="polite">
        <Result of={resolveUnknown} success="Recorded. Resume the operation when you are ready." />
      </div>
    </Panel>
  );
}

/**
 * What became of an action the owner just decided on this page: it takes the approval card's
 * place, so the decision has a visible end, and follows the action's state live.
 */
export function DecidedNote({
  execution,
  decision,
  hostName,
  onDismiss,
}: {
  execution: Schemas["ExecutionDto"];
  decision: "approved" | "denied";
  hostName: (id: string) => string;
  onDismiss: () => void;
}) {
  const look = executionLook(execution.state);
  const settledBadly = ["failed", "unavailable", "not_run", "outcome_unknown"].includes(
    execution.state,
  );
  return (
    <Panel as="section" className={styles.decided} aria-live="polite" aria-label="Your decision">
      <p className={styles.decidedLine}>
        <Icon name={decision === "approved" ? "ok" : "close"} draw size={18} />
        <span>
          You {decision} <code>{contractName(execution.contract)}</code> on{" "}
          <HostName>{hostName(execution.host_id)}</HostName>
        </span>
        <StatusText tone={look.tone} icon={look.icon}>
          {look.label}
        </StatusText>
        <Button variant="link" onClick={onDismiss}>
          Dismiss
        </Button>
      </p>
      {settledBadly && execution.reason && (
        <p className={styles.soft}>Why: {localizeTimes(execution.reason)}</p>
      )}
    </Panel>
  );
}
