/** One message: the owner's question, or the Operator's answer with the reads it made. */
import { StitchWriting } from "../../ui/Stitch";
import { DomovoiMark } from "../../ui/Domovoi";
import { Button, Tag } from "../../ui/kit";
import { Icon } from "../../ui/icons";
import { describeError } from "../../ui/states";
import { ToolChips, When } from "./bits";
import type { Message } from "./data";
import type { LiveAnswer } from "./live";
import { failureText, messageStatus, toolActivity } from "./tone";
import styles from "./MessageItem.module.css";

type RetryState = { onRetry: () => void; pending: boolean; error: unknown };

type Props = {
  message: Message;
  host: string | null;
  /** True for a message that arrived while the conversation was open; only those animate in. */
  fresh?: boolean;
  /** The answer as it is being written, for a pending answer. */
  live?: LiveAnswer | null;
  /** Set only for the last answer after it failed or was stopped. */
  retry?: RetryState;
};

/** Draws a question or an answer. A stored answer always replaces the streamed text. */
export function MessageItem({ message, host, live, retry, fresh = false }: Props) {
  if (message.role === "user") {
    return (
      <li className={`${styles.user} ${fresh ? styles.fresh : ""}`}>
        <p className={styles.text}>{message.text}</p>
        <When at={message.created_at} />
      </li>
    );
  }
  const status = messageStatus(message.status);
  const pending = message.status === "pending";
  const streamed = pending && live ? live : null;
  return (
    <li className={`${styles.answer} ${fresh ? styles.fresh : ""}`}>
      <div className={styles.who}>
        <DomovoiMark size={18} />
        <span>Operator</span>
        {status && (
          <Tag tone={status.tone} icon={status.icon}>
            {status.word}
          </Tag>
        )}
        <When at={message.completed_at ?? message.created_at} />
      </div>
      {streamed && streamed.tools.length > 0 && (
        <ul className={styles.activity} aria-label="What the Operator is reading">
          {streamed.tools.map((t, index) => (
            <li key={`${t.tool}-${index}`} className={t.failed ? styles.activityFailed : undefined}>
              <Icon name={t.finished ? (t.failed ? "close" : "ok") : "running"} size={12} />
              {toolActivity(t.tool, host)}
              {t.finished ? "" : "…"}
            </li>
          ))}
        </ul>
      )}
      {pending && (
        <p className={styles.text} aria-live="polite">
          {streamed?.text || (
            <span className={styles.waiting}>
              <StitchWriting label="The Operator is thinking" />
              Thinking
            </span>
          )}
        </p>
      )}
      {!pending && message.text && <p className={styles.text}>{message.text}</p>}
      {(message.status === "failed" || message.status === "cancelled") && (
        <p className={styles.failure} role={message.status === "failed" ? "alert" : undefined}>
          <Icon name={message.status === "failed" ? "alert" : "stop"} />
          <span>{failureText(message)}</span>
        </p>
      )}
      {!pending && <ToolChips tools={message.tools} host={host} />}
      {retry && (
        <div className={styles.retry}>
          <Button
            icon="verified"
            onClick={retry.onRetry}
            disabledReason={retry.pending ? "Asking again…" : undefined}
          >
            Retry
          </Button>
          {retry.error ? (
            <span className={styles.retryError} role="alert">
              {describeError(retry.error)}
            </span>
          ) : null}
        </div>
      )}
    </li>
  );
}
