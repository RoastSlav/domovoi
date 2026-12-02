/** The centre of the Operator page: one conversation with its title, scope and Delete. */
import { Link } from "react-router";
import { Icon } from "../../ui/icons";
import { DomovoiMark } from "../../ui/Domovoi";
import { StatusText } from "../../ui/kit";
import { LoadError, Loading } from "../../ui/states";
import { ScopeChip, When } from "./bits";
import { ConversationView } from "./ConversationView";
import { DeleteConversation } from "./DeleteConversation";
import { isAnswering, useConversation, useOperation } from "./data";
import { MemoryMeter } from "./MemoryMeter";
import { operationStatus, scopeHost } from "./tone";
import styles from "./OperatorPage.module.css";

/** The operation a conversation belongs to, as a link with its state. */
function AttachedOperation({ id }: { id: string }) {
  const query = useOperation(id);
  if (!query.data) return null;
  const operation = query.data.operation;
  const status = operationStatus(operation.status);
  return (
    <Link className={styles.attached} to={`/operations/${operation.id}`}>
      <StatusText tone={status.tone} icon={status.icon}>
        {status.word}
      </StatusText>
      <span>{operation.goal}</span>
      <Icon name="chevron" size={14} />
    </Link>
  );
}

/** Heads the conversation and draws it; the right column is left to the page. */
export function ConversationPane({ id, onDeleted }: { id: string; onDeleted: () => void }) {
  const query = useConversation(id);
  if (query.isPending) {
    return <Loading label="Loading the conversation" />;
  }
  if (query.isError) {
    return <LoadError error={query.error} onRetry={() => void query.refetch()} />;
  }
  const conversation = query.data;
  const title = conversation.title || "New conversation";
  const questions = conversation.messages.filter((m) => m.role === "user").length;
  const reads = conversation.messages.flatMap((m) => m.tools);
  const failedReads = reads.filter((t) => t.failed).length;
  return (
    <>
      <header className={styles.paneHeader} data-stale={query.isPlaceholderData || undefined}>
        <span className={styles.paneBadge} aria-hidden="true">
          <DomovoiMark size={22} />
        </span>
        <div key={`title-${conversation.id}`} className={styles.paneTitle}>
          <h2>{title}</h2>
          <span className={styles.paneMeta}>
            <ScopeChip scope={conversation.scope} />
            <span>
              Started <When at={conversation.created_at} />
            </span>
            {conversation.operation_id && <AttachedOperation id={conversation.operation_id} />}
            {questions > 0 && (
              <span>
                {questions} question{questions === 1 ? "" : "s"}
                {reads.length > 0 &&
                  ` · ${reads.length} read${reads.length === 1 ? "" : "s"} of the host`}
                {failedReads > 0 && ` (${failedReads} failed)`}
              </span>
            )}
            <MemoryMeter messages={conversation.messages} host={scopeHost(conversation.scope)} />
          </span>
        </div>
        <DeleteConversation
          key={`delete-${conversation.id}`}
          id={conversation.id}
          answering={isAnswering(conversation)}
          onDeleted={onDeleted}
        />
      </header>
      <ConversationView id={id} />
    </>
  );
}
