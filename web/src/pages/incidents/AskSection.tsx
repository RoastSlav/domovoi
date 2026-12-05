/**
 * Ask about this incident, drawn like the Operator's chat: the questions and answers on a stitched
 * thread, the question shown the moment it is sent, the Operator working on it (with the seconds it
 * takes), and the answer flowing in when it comes. The model remembers these turns until cleared.
 */
import { useLayoutEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import { Button, Panel, SectionHeading } from "../../ui/kit";
import { LoadError, Loading } from "../../ui/states";
import { SettledAnswer } from "../operator/AnswerBody";
import { AnswerStep, QuestionStep, Thread, WorkingLine } from "../operator/Thread";
import { useFollowups, useIncidentCommands, useNoModel } from "./queries";
import { Result } from "./Result";
import { Time } from "./Time";
import styles from "./Sections.module.css";
import composer from "../operator/Composer.module.css";

/**
 * Who asked, in words. The hub names the web account as `user:<id>`; there is one owner account,
 * so in the owner's own UI that is "You" and the id never reaches the screen. Chat names stay.
 */
function askedBy(who: string): string {
  return who.startsWith("user:") ? "You" : who;
}

/** The question box and the earlier questions and answers. */
export function AskSection({ id }: { id: string }) {
  const followups = useFollowups(id);
  const { ask, clear } = useIncidentCommands(id);
  const [question, setQuestion] = useState("");
  // The question being answered now, shown at once; and the answer that just came, which flows in.
  const [asking, setAsking] = useState<{ text: string; at: string } | null>(null);
  const [fresh, setFresh] = useState<string | null>(null);
  const turns = followups.data?.turns ?? [];
  // This hub runs without the model, so there is nobody to answer. Say so once, plainly.
  const noModel = useNoModel(id);
  const unavailable = noModel
    ? "The model is not set up on this hub, so questions cannot be answered."
    : undefined;

  const missing =
    question.trim().length === 0
      ? "Write a question first."
      : question.length > 1000
        ? "Keep the question to 1000 characters."
        : undefined;

  const send = () => {
    if (missing || ask.isPending || unavailable) return;
    const text = question.trim();
    clear.reset();
    setAsking({ text, at: new Date().toISOString() });
    // The box empties at once, as in the Operator; a failed ask puts the question back.
    setQuestion("");
    ask.mutate(text, {
      onSuccess: (data) => setFresh(data.answer),
      onError: () => setQuestion(text),
      onSettled: () => setAsking(null),
    });
  };
  const submit = (event: FormEvent) => {
    event.preventDefault();
    send();
  };
  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      send();
    }
  };

  // The thread scrolls inside its card, about five steps high, and keeps to the newest.
  const scroller = useRef<HTMLDivElement>(null);
  const steps = turns.length + (asking ? 1 : 0);
  useLayoutEffect(() => {
    const box = scroller.current;
    if (box) box.scrollTop = box.scrollHeight;
  }, [steps, fresh]);

  // The answer that just came, until the remembered turns include it.
  const late = ask.data && !turns.some((t) => t.answer === ask.data.answer) ? ask.data : null;

  return (
    <section aria-labelledby="ask-title">
      <SectionHeading id="ask-title" note="It reads, it never changes anything">
        Ask about this incident
      </SectionHeading>
      <Panel className={styles.askCard}>
        {followups.isPending ? (
          <Loading label="Loading the conversation" />
        ) : noModel ? (
          <p className={styles.muted}>{unavailable}</p>
        ) : followups.isError ? (
          <LoadError error={followups.error} onRetry={() => void followups.refetch()} />
        ) : (
          (turns.length > 0 || asking || late) && (
            <div
              ref={scroller}
              className={styles.askThread}
              tabIndex={0}
              aria-label="Questions and answers, newest at the bottom"
            >
              <Thread label="Questions and answers">
                {turns.flatMap((turn, i) => [
                  <QuestionStep
                    key={`q${i}`}
                    who={askedBy(turn.asked_by)}
                    when={<Time at={turn.at} />}
                  >
                    {turn.question}
                  </QuestionStep>,
                  <AnswerStep key={`a${i}`} working={false}>
                    <SettledAnswer text={turn.answer} reveal={turn.answer === fresh} />
                  </AnswerStep>,
                ])}
                {late && (
                  <AnswerStep key="late" working={false} fresh>
                    <SettledAnswer text={late.answer} reveal={late.answer === fresh} />
                  </AnswerStep>
                )}
                {asking && [
                  <QuestionStep key="asking-q" fresh sending>
                    {asking.text}
                  </QuestionStep>,
                  <AnswerStep key="asking-a" working fresh>
                    <WorkingLine since={asking.at} doing="Reading the incident and thinking" />
                  </AnswerStep>,
                ]}
              </Thread>
            </div>
          )
        )}
        <form className={composer.composer} onSubmit={submit}>
          <div
            className={`${composer.box} ${styles.askBox}`}
            data-blocked={ask.isPending ? "" : undefined}
          >
            <label className={composer.label} htmlFor={`ask-${id}`}>
              Your question
            </label>
            <textarea
              id={`ask-${id}`}
              className={composer.field}
              rows={1}
              maxLength={1000}
              value={question}
              placeholder="Why did this start? Is it safe to wait until morning?"
              onChange={(e) => setQuestion(e.target.value)}
              onKeyDown={onKeyDown}
            />
            <div className={`${composer.footer} ${styles.askFooter}`}>
              <span className={`${composer.hint} ${styles.askHint}`}>
                About this incident · read-only · Enter sends, Shift+Enter adds a line
              </span>
              <span className={styles.askActions}>
                <Button
                  variant="link"
                  onClick={() => {
                    ask.reset();
                    setFresh(null);
                    clear.mutate();
                  }}
                  disabledReason={
                    clear.isPending
                      ? "Clearing…"
                      : turns.length === 0
                        ? "There is nothing to clear."
                        : undefined
                  }
                >
                  Start over
                </Button>
                <Button
                  type="submit"
                  variant="primary"
                  icon="send"
                  disabledReason={
                    unavailable ?? (ask.isPending ? "Waiting for the answer…" : missing)
                  }
                >
                  Ask
                </Button>
              </span>
            </div>
          </div>
        </form>
        <div aria-live="polite" className={styles.askResult}>
          {ask.isError && <Result of={ask} success="" />}
          <Result of={clear} success="Cleared. The next question starts fresh." />
        </div>
      </Panel>
    </section>
  );
}
