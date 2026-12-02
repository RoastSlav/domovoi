/**
 * One step of the conversation on its running-stitch thread: the owner's question with a linen
 * badge, or the Operator's answer with its stitched Domovoi badge, whose ring keeps stitching
 * round while it works.
 */
import { DomovoiMark } from "../../ui/Domovoi";
import { Icon } from "../../ui/icons";
import { Button, Tag } from "../../ui/kit";
import { describeError } from "../../ui/states";
import { PendingAnswer, SettledAnswer } from "./AnswerBody";
import { ToolChips, When } from "./bits";
import type { Message } from "./data";
import type { LiveAnswer } from "./live";
import { failureText, messageStatus } from "./tone";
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
  /** A question sent from this page that the hub has not stored yet. */
  sending?: boolean;
};

/** The Operator's badge: the domovoi mark in a stitched ring that turns while it works. */
function OperatorBadge({ working }: { working: boolean }) {
  return (
    <span className={`${styles.badge} ${styles.operatorBadge}`} data-working={working || undefined}>
      <svg className={styles.ring} viewBox="0 0 36 36" aria-hidden="true" focusable="false">
        <circle cx="18" cy="18" r="16.5" pathLength="100" />
      </svg>
      <DomovoiMark size={18} />
    </span>
  );
}

/** Draws a question or an answer. A stored answer always replaces the streamed text. */
export function MessageItem({ message, host, live, retry, fresh = false, sending = false }: Props) {
  if (message.role === "user") {
    return (
      <li className={`${styles.step} ${styles.question} ${fresh ? styles.fresh : ""}`}>
        <span className={`${styles.badge} ${styles.youBadge}`} aria-hidden="true">
          <Icon name="question" size={16} />
        </span>
        <div className={styles.content}>
          <div className={styles.who}>
            <span>You</span>
            {sending ? (
              <span className={styles.sending}>Sending…</span>
            ) : (
              <When at={message.created_at} />
            )}
          </div>
          <p className={styles.questionText}>{message.text}</p>
        </div>
      </li>
    );
  }
  const status = messageStatus(message.status);
  const pending = message.status === "pending";
  return (
    <li className={`${styles.step} ${styles.answer} ${fresh ? styles.fresh : ""}`}>
      <OperatorBadge working={pending} />
      <div className={styles.content}>
        <div className={styles.who}>
          <span>Operator</span>
          {status && !pending && (
            <Tag tone={status.tone} icon={status.icon} outline>
              {status.word}
            </Tag>
          )}
          {!pending && <When at={message.completed_at ?? message.created_at} />}
        </div>
        {pending ? (
          <PendingAnswer message={message} live={live ?? null} host={host} />
        ) : (
          message.text && <SettledAnswer text={message.text} />
        )}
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
              icon="refresh"
              onClick={retry.onRetry}
              disabledReason={retry.pending ? "Asking again…" : undefined}
            >
              Ask again
            </Button>
            {retry.error ? (
              <span className={styles.retryError} role="alert">
                {describeError(retry.error)}
              </span>
            ) : null}
          </div>
        )}
      </div>
    </li>
  );
}
