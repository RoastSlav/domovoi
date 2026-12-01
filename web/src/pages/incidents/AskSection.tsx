/** Ask about this incident: a question box, the answer, and the conversation the model remembers. */
import { useState, type FormEvent } from "react";
import { Button, Panel, SectionHeading } from "../../ui/kit";
import { LoadError, Loading } from "../../ui/states";
import { useFollowups, useIncidentCommands, useNoModel } from "./queries";
import { Result } from "./Result";
import { Time } from "./Time";
import styles from "./Sections.module.css";
import form from "./Actions.module.css";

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

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!missing) {
      clear.reset();
      ask.mutate(question.trim(), { onSuccess: () => setQuestion("") });
    }
  };

  return (
    <section aria-labelledby="ask-title">
      <SectionHeading id="ask-title" note="It reads, it never changes anything">
        Ask about this incident
      </SectionHeading>
      <Panel className={styles.card}>
        {followups.isPending ? (
          <Loading label="Loading the conversation" />
        ) : noModel ? (
          <p className={styles.muted}>{unavailable}</p>
        ) : followups.isError ? (
          <LoadError error={followups.error} onRetry={() => void followups.refetch()} />
        ) : (
          turns.length > 0 && (
            <ol className={styles.turns} aria-label="Earlier questions">
              {turns.map((turn, i) => (
                <li key={i}>
                  <p className={styles.question}>
                    {turn.question}
                    <small>
                      {askedBy(turn.asked_by)}, <Time at={turn.at} />
                    </small>
                  </p>
                  <p className={styles.answer}>{turn.answer}</p>
                </li>
              ))}
            </ol>
          )
        )}
        {ask.data && !turns.some((t) => t.answer === ask.data.answer) && (
          <p className={styles.answer} aria-live="polite">
            {ask.data.answer}
          </p>
        )}
        <form className={styles.askForm} onSubmit={submit}>
          <label className={form.field}>
            <span className="visually-hidden">Your question</span>
            <textarea
              rows={2}
              maxLength={1000}
              value={question}
              placeholder="Why did this start? Is it safe to wait until morning?"
              onChange={(e) => setQuestion(e.target.value)}
            />
          </label>
          <div className={form.formActions}>
            <Button
              type="submit"
              icon="send"
              disabledReason={unavailable ?? (ask.isPending ? "Waiting for the answer…" : missing)}
            >
              {ask.isPending ? "Asking…" : "Ask"}
            </Button>
            <Button
              variant="link"
              onClick={() => {
                ask.reset();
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
              Clear the conversation
            </Button>
          </div>
        </form>
        <div aria-live="polite">
          {ask.isError && <Result of={ask} success="" />}
          <Result of={clear} success="Cleared. The next question starts fresh." />
        </div>
      </Panel>
    </section>
  );
}
