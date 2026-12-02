/**
 * The Operator page with no conversation open: what the Operator is, and a quick start. A picked
 * question starts an all-hosts chat and asks it at once; New chat chooses one host first.
 */
import { useState } from "react";
import { api, unwrap } from "../../api/client";
import { DomovoiMark } from "../../ui/Domovoi";
import { Icon } from "../../ui/icons";
import { Button, RowButton } from "../../ui/kit";
import { describeError } from "../../ui/states";
import { useCreateConversation } from "./data";
import { suggestionsFor } from "./Suggestions";
import styles from "./OperatorPage.module.css";

/** The intro; `onOpen` opens a conversation by id, `onNew` starts choosing a scope. */
export function Intro({ onNew, onOpen }: { onNew: () => void; onOpen: (id: string) => void }) {
  const create = useCreateConversation();
  const [asking, setAsking] = useState<string | null>(null);
  const [failed, setFailed] = useState<unknown>(null);

  const ask = async (text: string) => {
    setAsking(text);
    setFailed(null);
    try {
      const conversation = await create.mutateAsync({ kind: "global" });
      await unwrap(
        api.POST("/api/v1/conversations/{id}/messages", {
          params: { path: { id: conversation.id } },
          body: { turn: crypto.randomUUID(), text },
        }),
      );
      onOpen(conversation.id);
    } catch (error) {
      setFailed(error);
      setAsking(null);
    }
  };

  return (
    <div className={styles.intro}>
      <span className={styles.introMark}>
        <DomovoiMark size={40} />
      </span>
      <h2 className={styles.introLead}>Ask the Operator</h2>
      <p className={styles.introNote}>
        It reads your hosts with read-only tools and answers in plain words. It never changes
        anything and never approves anything.
      </p>
      <ul className={`${styles.introAsks} stagger`} aria-label="Start with a question">
        {suggestionsFor(null).map((q) => (
          <li key={q}>
            <RowButton
              className={styles.introAsk}
              onClick={() => void ask(q)}
              disabledReason={asking ? "Starting the chat…" : undefined}
              data-busy={asking === q || undefined}
            >
              <Icon name="question" size={14} />
              <span>{q}</span>
              <Icon name="chevron" size={14} />
            </RowButton>
          </li>
        ))}
      </ul>
      <div className={styles.introOr}>
        <span>or ask about one host</span>
        <Button icon="operator" onClick={onNew}>
          New chat…
        </Button>
      </div>
      {failed ? (
        <p className={styles.introError} role="alert">
          {describeError(failed)}
        </p>
      ) : null}
    </div>
  );
}
