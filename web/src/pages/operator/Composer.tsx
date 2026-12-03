/** Where the owner writes a question. The unsent draft is kept per conversation for the session. */
import { useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Icon } from "../../ui/icons";
import { Button } from "../../ui/kit";
import { describeError } from "../../ui/states";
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
  /** Why a question cannot be sent now, such as an answer still being written. */
  blockedReason?: string;
  /** A question to start from (a picked suggestion), focused and ready to send. */
  initialText?: string;
  /** What the conversation asks about, in words: "Asking about nas". */
  scopeWords?: string;
  /** A warning pinned above the field, such as an all-hosts chat having no tools. */
  notice?: ReactNode;
  /** Hides the notice; when given, the notice has a close button. */
  onDismissNotice?: () => void;
  /** A small control after the hint under the field, such as bringing a hidden notice back. */
  hintAction?: ReactNode;
  /** Called as a question is sent, before the hub answers. */
  onSend?: () => void;
  /** While an answer is written, Stop takes Send's place, so nothing around it moves. */
  stop?: { onStop: () => void; pending: boolean; error: string | null };
};

/**
 * The question field and the Send button; the scope is shown once, in the conversation header. Enter sends, Shift+Enter starts a new line.
 * Callers key it by conversation, so a different conversation starts from its own draft.
 */
export function Composer({
  conversationId,
  blockedReason,
  initialText,
  scopeWords,
  notice,
  onDismissNotice,
  hintAction,
  onSend,
  stop,
}: Props) {
  const [text, setText] = useState(() => initialText ?? readDraft(conversationId));
  const turn = useRef<string | null>(null);
  const send = useSendMessage(conversationId);
  const fieldId = useId();

  const update = (value: string) => {
    setText(value);
    writeDraft(conversationId, value);
    turn.current = null;
    if (send.isError) send.reset();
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
    onSend?.();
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
      {notice && (
        <div className={styles.notice} role="note">
          <Icon name="info" size={14} />
          {notice}
          {onDismissNotice && (
            <button
              type="button"
              className={styles.dismiss}
              aria-label="Hide this note"
              onClick={onDismissNotice}
            >
              <Icon name="close" size={14} />
            </button>
          )}
        </div>
      )}
      <div className={styles.box} data-blocked={blockedReason ? "" : undefined}>
        <label className={styles.label} htmlFor={fieldId}>
          Your question
        </label>
        <textarea
          id={fieldId}
          className={styles.field}
          rows={1}
          value={text}
          // A picked suggestion is ready to send or change.
          autoFocus={Boolean(initialText)}
          placeholder="Ask about your hosts…"
          onChange={(event) => update(event.target.value)}
          onKeyDown={onKeyDown}
        />
        <div className={styles.footer}>
          {/* One fixed slot for the hint, the length warning or a failed send, so nothing moves. */}
          {stop?.error ? (
            <span className={styles.error} role="alert">
              {stop.error}
            </span>
          ) : send.isError ? (
            <span className={styles.error} role="alert">
              {describeError(send.error)} Your question is kept.
            </span>
          ) : (
            <span className={styles.hintRow}>
              <span className={trimmed.length > MAX ? styles.over : styles.hint}>
                {trimmed.length > MAX * 0.8
                  ? `${trimmed.length} / ${MAX}`
                  : `${scopeWords ?? "Asking"} · Enter sends, Shift+Enter adds a line`}
              </span>
              {hintAction}
            </span>
          )}
          {stop ? (
            <Button
              icon="stop"
              onClick={stop.onStop}
              disabledReason={stop.pending ? "Stopping…" : undefined}
            >
              Stop answering
            </Button>
          ) : (
            <Button type="submit" variant="primary" icon="send" disabledReason={reason}>
              Send
            </Button>
          )}
        </div>
      </div>
    </form>
  );
}
