/** The centre of the Operator page: one conversation with its title, scope and Delete. */
import { LoadError, Loading } from "../../ui/states";
import { ScopeChip, When } from "./bits";
import { ConversationView } from "./ConversationView";
import { DeleteConversation } from "./DeleteConversation";
import { isAnswering, useConversation } from "./data";
import styles from "./OperatorPage.module.css";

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
  return (
    <>
      <header className={styles.paneHeader} data-stale={query.isPlaceholderData || undefined}>
        <div className={styles.paneTitle}>
          <h2>{conversation.title || "New conversation"}</h2>
          <span className={styles.paneMeta}>
            <ScopeChip scope={conversation.scope} />
            <span>
              Started <When at={conversation.created_at} />
            </span>
          </span>
        </div>
        <DeleteConversation
          key={id}
          id={id}
          answering={isAnswering(conversation)}
          onDeleted={onDeleted}
        />
      </header>
      <ConversationView id={id} />
    </>
  );
}
