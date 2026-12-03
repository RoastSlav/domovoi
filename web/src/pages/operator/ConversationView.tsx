/** The conversation itself: messages, the answer as it is written, Stop, Ask again and the composer. */
import { useLayoutEffect, useRef, useState } from "react";
import { Button } from "../../ui/kit";
import { LoadError, Loading, describeError } from "../../ui/states";
import { Composer } from "./Composer";
import { SENDING, isAnswering, useCancelTurn, useConversation, useRetryMessage } from "./data";
import { useLiveAnswer } from "./live";
import { memoryOf } from "./memory";
import { MessageItem } from "./MessageItem";
import { MoveToHost } from "./MoveToHost";
import { Suggestions } from "./Suggestions";
import { Thread } from "./Thread";
import { scopeHost } from "./tone";
import styles from "./ConversationView.module.css";

/** Shown in an all-hosts conversation, which has no tools at all, not even read-only ones. */
export const GLOBAL_NOTE =
  "An all-hosts chat has no tools, not even read-only ones: it cannot read logs, ports, services or containers. It answers only from what Domovoi already has (incidents, notes and the overview). To let it read a host, choose that host, or move the chat to it later.";

/** Set once the owner closes the all-hosts notice; it then stays closed in every such chat. */
const NOTE_HIDDEN = "domovoi.operator.noToolsNoteHidden";

function readHidden(): boolean {
  try {
    return localStorage.getItem(NOTE_HIDDEN) === "1";
  } catch {
    return false;
  }
}

/** The same, short, pinned above the question field. */
export const GLOBAL_NOTICE =
  "No tools in an all-hosts chat: it cannot read logs, ports or services. Move it to a host to check them.";

/** Keeps a scroller on its newest content while the reader is at the bottom. */
function useStickToBottom(resetKey: string) {
  const scroller = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const atEnd = useRef(true);
  const [away, setAway] = useState(false);

  useLayoutEffect(() => {
    const box = scroller.current;
    const inner = content.current;
    if (!box || !inner) return undefined;
    // A conversation opens at its newest message, before the first paint.
    atEnd.current = true;
    box.scrollTop = box.scrollHeight;
    if (typeof ResizeObserver === "undefined") return undefined;
    const follow = new ResizeObserver(() => {
      if (atEnd.current) box.scrollTop = box.scrollHeight;
    });
    follow.observe(inner);
    return () => follow.disconnect();
  }, [resetKey]);

  const onScroll = () => {
    const box = scroller.current;
    if (!box) return;
    atEnd.current = box.scrollHeight - box.scrollTop - box.clientHeight < 40;
    setAway(!atEnd.current);
  };
  const toEnd = () => {
    const box = scroller.current;
    if (!box) return;
    atEnd.current = true;
    const reduce = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    box.scrollTo({ top: box.scrollHeight, behavior: reduce ? "auto" : "smooth" });
  };
  return { scroller, content, away, onScroll, toEnd, stick: () => (atEnd.current = true) };
}

/** Draws one conversation and lets the owner ask, stop and ask again. It never approves anything. */
export function ConversationView({ id }: { id: string }) {
  const [noteHidden, setNoteHidden] = useState(() => readHidden());
  const hideNote = () => {
    setNoteHidden(true);
    try {
      localStorage.setItem(NOTE_HIDDEN, "1");
    } catch {
      // Storage can be blocked; the note then stays hidden on this page only.
    }
  };

  const query = useConversation(id);
  const live = useLiveAnswer(id);
  const cancel = useCancelTurn(id);
  const retry = useRetryMessage(id);
  const conversation = query.data;
  const { scroller, content, away, onScroll, toEnd, stick } = useStickToBottom(
    conversation?.id ?? "",
  );
  const [seed, setSeed] = useState({ text: "", n: 0 });

  // Turns already there when a conversation opens appear at once; only new ones rise in.
  const [opened, setOpened] = useState<{ id: string; turns: Set<string> }>({
    id: "",
    turns: new Set(),
  });
  if (conversation && !query.isPlaceholderData && opened.id !== conversation.id) {
    setOpened({ id: conversation.id, turns: new Set(conversation.messages.map((m) => m.turn)) });
  }

  if (query.isPending) return <Loading label="Loading the conversation" />;
  if (query.isError) return <LoadError error={query.error} onRetry={() => void query.refetch()} />;

  const data = query.data;
  const host = scopeHost(data.scope);
  const answering = isAnswering(data);
  const pendingTurn =
    data.turn_in_progress?.turn ?? data.messages.find((m) => m.status === "pending")?.turn ?? null;
  const memory = memoryOf(data.messages);
  // Where the Operator's memory begins, when the conversation has outgrown it.
  const forgetsBefore = memory.remembered < memory.total ? memory.firstRemembered : null;
  const last = data.messages.at(-1);
  const retryable =
    last && last.role === "assistant" && (last.status === "failed" || last.status === "cancelled")
      ? last
      : null;

  return (
    <div className={styles.view} data-stale={query.isPlaceholderData || undefined}>
      <div key={`messages-${data.id}`} className={styles.scroll} ref={scroller} onScroll={onScroll}>
        <div ref={content} className={styles.inner}>
          {data.scope.kind === "global" && <p className={styles.note}>{GLOBAL_NOTE}</p>}
          {data.scope.kind === "host" && data.scope.host_name == null && (
            <p className={styles.note}>
              This host was removed, so the Operator answers without reading it.
            </p>
          )}
          {data.messages.length === 0 ? (
            <Suggestions host={host} onPick={(text) => setSeed({ text, n: seed.n + 1 })} />
          ) : (
            <Thread label="Messages">
              {data.messages.map((message) => [
                message.id === forgetsBefore && (
                  <li key="memory" className={styles.memoryLine}>
                    <span>
                      The Operator no longer remembers the messages above; it is given only the ones
                      below.
                    </span>
                  </li>
                ),
                <MessageItem
                  // By turn and role, so a question shown before the hub stored it stays put.
                  key={`${message.role}-${message.turn}`}
                  message={message}
                  sending={message.id.startsWith(SENDING) && message.role === "user"}
                  fresh={opened.id === data.id && !opened.turns.has(message.turn)}
                  host={host}
                  live={
                    live && (live.message === message.id || live.turn === message.turn)
                      ? live
                      : null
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
                />,
              ])}
            </Thread>
          )}
        </div>
        {away && (
          <div className={styles.jump}>
            <Button icon="arrowDown" onClick={toEnd}>
              Newest
            </Button>
          </div>
        )}
      </div>
      <Composer
        key={`${id}-${seed.n}`}
        conversationId={id}
        initialText={seed.n ? seed.text : undefined}
        scopeWords={
          host ? `Asking about ${host} · read-only tools` : "Asking about all hosts · no tools"
        }
        notice={
          host || noteHidden ? undefined : (
            <>
              <span>{GLOBAL_NOTICE}</span>
              <MoveToHost
                conversationId={id}
                blockedReason={answering ? "Wait for the answer, or stop it first." : undefined}
              />
            </>
          )
        }
        onDismissNotice={hideNote}
        hintAction={
          !host && noteHidden ? (
            <Button variant="link" size="small" onClick={() => setNoteHidden(false)}>
              Move to a host
            </Button>
          ) : undefined
        }
        onSend={stick}
        blockedReason={answering ? "Wait for the answer, or stop it first." : undefined}
        stop={
          answering && pendingTurn
            ? {
                onStop: () => cancel.mutate(pendingTurn),
                pending: cancel.isPending,
                error: cancel.isError ? describeError(cancel.error) : null,
              }
            : undefined
        }
      />
    </div>
  );
}
