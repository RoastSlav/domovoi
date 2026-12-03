/** Ask the Operator from Home: starts an all-hosts conversation and opens it. */
import { useId, useState, type FormEvent } from "react";
import { Collapse } from "../../ui/Collapse";
import { Icon } from "../../ui/icons";
import { Button, Chip } from "../../ui/kit";
import { StitchWriting } from "../../ui/Stitch";
import { describeError } from "../../ui/states";
import { useAskOperator } from "../operator/ask";
import styles from "./AskBox.module.css";

/** The question box under the status sentence. */
export function AskBox() {
  const [text, setText] = useState("");
  const errorId = useId();

  const ask = useAskOperator();

  // The error line keeps its last words while it closes, so it can glide shut.
  const error = ask.isError ? describeError(ask.error) : null;
  const [lastError, setLastError] = useState(error);
  if (error && error !== lastError) {
    setLastError(error);
  }

  const question = text.trim();
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (question && !ask.isPending) ask.mutate(question);
  };

  return (
    <form className={styles.form} onSubmit={submit} role="search" aria-label="Ask the Operator">
      <div className={styles.ask}>
        <Icon name="operator" size={18} />
        <input
          value={text}
          onChange={(event) => setText(event.target.value)}
          placeholder="Ask about your hosts…"
          aria-label="Ask the Operator"
          aria-describedby={ask.isError ? errorId : undefined}
          maxLength={1000}
        />
        <Chip icon="hosts">All hosts</Chip>
        <Button
          type="submit"
          disabledReason={
            ask.isPending ? "Sending your question" : question ? undefined : "Type a question first"
          }
        >
          {ask.isPending ? (
            <>
              <StitchWriting label="Starting the chat" />
              Asking
            </>
          ) : (
            "Ask"
          )}
        </Button>
      </div>
      <Collapse open={error !== null}>
        <p className={styles.error} id={errorId} role="alert">
          <Icon name="alert" />
          {error ?? lastError}
        </p>
      </Collapse>
    </form>
  );
}
