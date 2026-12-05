/**
 * A security event's question with two answers to pick, and the line that stays once it is
 * answered. "Yes, this was me" from the web closes the incident as expected, the same as
 * Dismiss; "No, I didn't do this" keeps it open.
 */
import { useState } from "react";
import type { UseMutationResult } from "@tanstack/react-query";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Icon } from "../../ui/icons";
import { Button, Panel, Tag } from "../../ui/kit";
import { Result } from "../incidents/Result";
import { absolute, relative } from "../incidents/Time";
import styles from "./OperationPage.module.css";

type Pick = Schemas["AnswerPick"];
type Answer = UseMutationResult<
  Schemas["OperationControlDto"],
  Error,
  { step: string; text: string; choice?: Pick }
>;

/** What the hub did with a pick, in the owner's words. */
const EFFECT: Record<string, string> = {
  dismissed: "Recorded. The incident is closed as expected.",
  escalated: "Recorded. The incident stays open, and the report now points to the credentials.",
  recorded: "Recorded as your answer. Dismiss the incident on the web to close it.",
  closed: "Recorded. The incident was already closed, so nothing else changed.",
};

/** The question with its two answers and an optional note. */
export function ConfirmCard({
  paused,
  question,
  answer,
}: {
  paused: boolean;
  question: Schemas["PendingQuestionDto"];
  answer: Answer;
}) {
  const [note, setNote] = useState("");
  const [picked, setPicked] = useState<Pick | null>(null);
  const blocked = paused ? "Resume the operation before answering." : undefined;
  const pick = (choice: Pick) => {
    setPicked(choice);
    answer.mutate({ step: question.step, text: note.trim(), choice });
  };
  const sending = (choice: Pick) =>
    answer.isPending && picked === choice ? "Sending…" : undefined;
  const busy = answer.isPending ? "Sending…" : blocked;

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
      <div className={styles.answer} role="group" aria-label="Answer the question">
        <label className={styles.field}>
          <span>Note (optional)</span>
          <textarea
            rows={2}
            maxLength={500}
            value={note}
            onChange={(e) => setNote(e.target.value)}
          />
          <small>
            Yes closes this incident as expected, the same as Dismiss, and keeps your note with it.
            No keeps it open.
          </small>
        </label>
        <div className={styles.formActions}>
          <Button
            variant="primary"
            icon="ok"
            onClick={() => pick("yes")}
            disabledReason={sending("yes") ?? busy}
          >
            Yes, this was me
          </Button>
          <Button icon="alert" onClick={() => pick("no")} disabledReason={sending("no") ?? busy}>
            No, I didn&apos;t do this
          </Button>
        </div>
      </div>
      <div aria-live="polite">
        <Result
          of={{ isSuccess: false, isError: answer.isError, error: answer.error }}
          success=""
        />
      </div>
    </Panel>
  );
}

/** What stays where the question was: the pick, the note and what it did. */
export function AnsweredLine({
  answer,
  effect,
}: {
  answer: Schemas["AnsweredQuestionDto"];
  effect: string | null | undefined;
}) {
  return (
    <Panel
      level={1}
      as="section"
      className={`${styles.decision} ${styles.ask}`}
      aria-label="Your answer"
    >
      <p className={styles.decisionKind}>
        <Tag tone={answer.choice === "no" ? "ochre" : "sage"} icon="ok">
          You answered
        </Tag>
        <span className={styles.soft}>
          <time dateTime={answer.at}>{relative(answer.at)}</time>
        </span>
      </p>
      <p className={styles.decisionTitle}>{answer.text}</p>
      {effect && EFFECT[effect] && (
        <p className={styles.soft} role="status">
          <Icon name="ok" /> {EFFECT[effect]}
        </p>
      )}
    </Panel>
  );
}

/** The card while a question waits and the line once a pick answered it, each folding in turn. */
export function ConfirmArea({
  paused,
  question,
  answered,
  answer,
}: {
  paused: boolean;
  question: Schemas["PendingQuestionDto"] | null | undefined;
  answered: Schemas["AnsweredQuestionDto"] | null | undefined;
  answer: Answer;
}) {
  // The last question stays on screen while its card folds away.
  const [last, setLast] = useState(question ?? null);
  if (question && question !== last) setLast(question);
  const showLine = !question && Boolean(answered?.choice);
  return (
    <>
      <Collapse open={Boolean(question)}>
        {last?.confirm && <ConfirmCard paused={paused} question={last} answer={answer} />}
      </Collapse>
      <Collapse open={showLine}>
        {answered && <AnsweredLine answer={answered} effect={answer.data?.effect} />}
      </Collapse>
    </>
  );
}
