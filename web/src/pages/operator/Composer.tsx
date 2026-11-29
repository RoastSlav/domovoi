/** Where the owner writes a question. The unsent draft is kept per conversation for the session. */
import { useId, useRef, useState, type KeyboardEvent } from "react";
import type { Schemas } from "../../api/client";
import { Button } from "../../ui/kit";
import { describeError } from "../../ui/states";
import { ScopeChip } from "./bits";
import { useSendMessage } from "./data";
import styles from "./Composer.module.css";

const MAX = 1000;
const draftKey = (id: string) => `domovoi.operator.draft.${id}`;

function readDraft(id: string): string {
  try {
    return sessionStorage.getItem(draftKey(id)) ?? "";
  } catch {
    return "";
  }
}

function writeDraft(id: string, text: string) {
  try {
    if (text) {
      sessionStorage.setItem(draftKey(id), text);
    } else {
      sessionStorage.removeItem(draftKey(id));
    }
  } catch {
    // Storage can be blocked; the draft then lives only in the field.
  }
}

type Props = {
  conversationId: string;
  scope: Schemas["ScopeDto"];
  /** Why a question cannot be sent now, such as an answer still being written. */
  blockedReason?: string;
};

/**
 * The question field, its scope and the Send button. Enter sends, Shift+Enter starts a new line.
 * Callers key it by conversation, so a different conversation starts from its own draft.
 */
export function Composer({ conversationId, scope, blockedReason }: Props) {
  const [text, setText] = useState(() => readDraft(conversationId));
  const turn = useRef<string | null>(null);
  const send = useSendMessage(conversationId);
  const fieldId = useId();

  const update = (value: string) => {
    setText(value);
    writeDraft(conversationId, value);
    turn.current = null;
  };

  const trimmed = text.trim();
  const reason =
    blockedReason ??
    (send.isPending
      ? "Sending…"
      : trimmed.length === 0
        ? "Write a question first."
        : trimmed.length > MAX
          ? `A question can have at most ${MAX} characters.`
          : undefined);

  const submit = () => {
    if (reason) {
      return;
    }
    // The same turn id is reused until the send succeeds, so repeating a failed send is safe.
    turn.current ??= crypto.randomUUID();
    send.mutate(
      { turn: turn.current, text: trimmed },
      {
        onSuccess: () => {
          turn.current = null;
          update("");
        },
      },
    );
  };

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      submit();
    }
  };

  return (
    <form
      className={styles.composer}
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      <div className={styles.scope}>
        <span>Asking about</span>
        <ScopeChip scope={scope} />
      </div>
      <label className={styles.label} htmlFor={fieldId}>
        Your question
      </label>
      <textarea
        id={fieldId}
        className={styles.field}
        rows={3}
        value={text}
        placeholder="Ask about your hosts…"
        onChange={(event) => update(event.target.value)}
        onKeyDown={onKeyDown}
      />
      <div className={styles.footer}>
        <span className={trimmed.length > MAX ? styles.over : styles.hint}>
          {trimmed.length > MAX * 0.8
            ? `${trimmed.length} / ${MAX}`
            : "Enter sends, Shift+Enter adds a line"}
        </span>
        <Button type="submit" variant="primary" icon="send" disabledReason={reason}>
          Send
        </Button>
      </div>
      {send.isError && (
        <p className={styles.error} role="alert">
          {describeError(send.error)} Your question is kept; send it again when ready.
        </p>
      )}
    </form>
  );
}
