/** Ask the Operator from Home: starts an all-hosts conversation and opens it. */
import { useMutation } from "@tanstack/react-query";
import { useId, useState, type FormEvent } from "react";
import { api, unwrap } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Icon } from "../../ui/icons";
import { Button, Chip } from "../../ui/kit";
import { StitchWriting } from "../../ui/Stitch";
import { describeError } from "../../ui/states";
import { useTransitionNavigate } from "../../shell/transition";
import styles from "./AskBox.module.css";

/** The question box under the status sentence. */
export function AskBox() {
  const [text, setText] = useState("");
  // Into the conversation with the page-change animation, where it shows the Operator at work.
  const navigate = useTransitionNavigate();
  const errorId = useId();

  const ask = useMutation({
    mutationFn: async (question: string) => {
      const conversation = await unwrap(
        api.POST("/api/v1/conversations", { body: { scope: { kind: "global" } } }),
      );
      const path = { params: { path: { id: conversation.id } } };
      try {
        await unwrap(
          api.POST("/api/v1/conversations/{id}/messages", {
            ...path,
            body: { turn: crypto.randomUUID(), text: question },
          }),
        );
      } catch (error) {
        // The question never arrived: do not leave an empty conversation behind for every try.
        await api.DELETE("/api/v1/conversations/{id}", path).catch(() => undefined);
        throw error;
      }
      return conversation.id;
    },
    onSuccess: (id) => navigate(`/operator/${id}`),
  });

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
