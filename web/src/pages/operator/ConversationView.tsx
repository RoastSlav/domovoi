/** The conversation itself: messages, the answer as it is written, Stop, Retry and the composer. */
import { useLayoutEffect, useRef, useState } from "react";
import { Button } from "../../ui/kit";
import { EmptyState, LoadError, Loading, describeError } from "../../ui/states";
import { isAnswering, useCancelTurn, useConversation, useRetryMessage } from "./data";
import { useLiveAnswer } from "./live";
import { MessageItem } from "./MessageItem";
import { Composer } from "./Composer";
import { scopeHost } from "./tone";
import styles from "./ConversationView.module.css";

/** Shown in an all-hosts conversation, which has no host tools today. */
export const GLOBAL_NOTE =
  "All-hosts chats answer from the summary of every host; pick a host to let it read that host.";

/** Draws one conversation and lets the owner ask, stop and retry. It never approves anything. */
export function ConversationView({ id }: { id: string }) {
  const query = useConversation(id);
  const live = useLiveAnswer(id);
  const cancel = useCancelTurn(id);
  const retry = useRetryMessage(id);
  const scroller = useRef<HTMLDivElement>(null);
  const conversation = query.data;
  const messageCount = conversation?.messages.length ?? 0;
  const shownId = conversation?.id ?? "";

  // The messages already there when a conversation opens appear at once; only the ones that
  // arrive while it is open rise in.
  const [opened, setOpened] = useState<{ id: string; ids: Set<string> }>({
    id: "",
    ids: new Set(),
  });
  if (conversation && !query.isPlaceholderData && opened.id !== conversation.id) {
    setOpened({ id: conversation.id, ids: new Set(conversation.messages.map((m) => m.id)) });
  }

  // Before paint, so a conversation never shows its top for a frame before jumping down.
  useLayoutEffect(() => {
    const element = scroller.current;
    if (element) {
      element.scrollTop = element.scrollHeight;
    }
  }, [shownId, messageCount, live?.text, live?.tools.length]);

  if (query.isPending) {
    return <Loading label="Loading the conversation" />;
  }
  if (query.isError) {
    return <LoadError error={query.error} onRetry={() => void query.refetch()} />;
  }

  const data = query.data;
  const host = scopeHost(data.scope);
  const answering = isAnswering(data);
  const pendingTurn =
    data.turn_in_progress?.turn ?? data.messages.find((m) => m.status === "pending")?.turn ?? null;
  const last = data.messages.at(-1);
  const retryable =
    last && last.role === "assistant" && (last.status === "failed" || last.status === "cancelled")
      ? last
      : null;

  return (
    <div className={styles.view} data-stale={query.isPlaceholderData || undefined}>
      <div key={`messages-${data.id}`} className={styles.scroll} ref={scroller}>
        {data.scope.kind === "global" && <p className={styles.note}>{GLOBAL_NOTE}</p>}
        {data.scope.kind === "host" && data.scope.host_name == null && (
          <p className={styles.note}>
            This host was removed, so the Operator answers without reading it.
          </p>
        )}
        {data.messages.length === 0 ? (
          <EmptyState>
            No questions yet. The Operator reads with read-only tools and changes nothing.
          </EmptyState>
        ) : (
          <ol className={styles.messages} aria-label="Messages">
            {data.messages.map((message) => (
              <MessageItem
                key={message.id}
                message={message}
                fresh={opened.id === data.id && !opened.ids.has(message.id)}
                host={host}
                live={
                  live && (live.message === message.id || live.turn === message.turn) ? live : null
                }
                retry={
                  retryable && retryable.id === message.id
                    ? {
                        onRetry: () => retry.mutate(message.id),
                        pending: retry.isPending,
                        error: retry.error,
                      }
                    : undefined
                }
              />
            ))}
          </ol>
        )}
      </div>
      {answering && pendingTurn && (
        <div className={styles.stop}>
          <Button
            icon="stop"
            onClick={() => cancel.mutate(pendingTurn)}
            disabledReason={cancel.isPending ? "Stopping…" : undefined}
          >
            Stop answering
          </Button>
          {cancel.isError && (
            <span className={styles.error} role="alert">
              {describeError(cancel.error)}
            </span>
          )}
        </div>
      )}
      <Composer
        key={id}
        conversationId={id}
        blockedReason={answering ? "Wait for the answer, or stop it first." : undefined}
      />
    </div>
  );
}
