/**
 * One step of the conversation on its running-stitch thread: the owner's question with a linen
 * badge, or the Operator's answer with its stitched Domovoi badge, whose ring keeps stitching
 * round while it works.
 */
import { Icon } from "../../ui/icons";
import { Button, Tag } from "../../ui/kit";
import { describeError } from "../../ui/states";
import { PendingAnswer, SettledAnswer, splitNote } from "./AnswerBody";
import { When } from "./bits";
import { RefCards } from "./Refs";
import { cleanRefs } from "./refData";
import { ToolChips } from "./ToolChips";
import type { Message } from "./data";
import type { LiveAnswer } from "./live";
import { AnswerStep, QuestionStep } from "./Thread";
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

/** Draws a question or an answer. A stored answer always replaces the streamed text. */
export function MessageItem({ message, host, live, retry, fresh = false, sending = false }: Props) {
  if (message.role === "user") {
    return (
      <QuestionStep fresh={fresh} sending={sending} when={<When at={message.created_at} />}>
        {message.text}
      </QuestionStep>
    );
  }
  const status = messageStatus(message.status);
  const pending = message.status === "pending";
  return (
    <AnswerStep
      working={pending}
      fresh={fresh}
      tag={
        status &&
        !pending && (
          <Tag tone={status.tone} icon={status.icon} outline>
            {status.word}
          </Tag>
        )
      }
      when={!pending && <When at={message.completed_at ?? message.created_at} />}
    >
      {pending ? (
        <PendingAnswer message={message} live={live ?? null} host={host} />
      ) : (
        message.text && (
          <>
            <SettledAnswer text={cleanRefs(message.text)} />
            <RefCards text={cleanRefs(message.text)} />
          </>
        )
      )}
      {(message.status === "failed" || message.status === "cancelled") && (
        <p className={styles.failure} role={message.status === "failed" ? "alert" : undefined}>
          <Icon name={message.status === "failed" ? "alert" : "stop"} />
          <span>{failureText(message)}</span>
        </p>
      )}
      {!pending && (
        <ToolChips tools={message.tools} host={host} note={splitNote(message.text).note} />
      )}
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
    </AnswerStep>
  );
}
