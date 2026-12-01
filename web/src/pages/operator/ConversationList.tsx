/** The left column of the Operator page: every conversation, newest first. */
import { Link } from "react-router";
import { Button } from "../../ui/kit";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { ScopeChip, When } from "./bits";
import { useConversationList, usePrefetchConversation } from "./data";
import styles from "./ConversationList.module.css";

/** Lists conversations with their scope and when they were last used. */
export function ConversationList({ currentId }: { currentId: string | undefined }) {
  const list = useConversationList();
  const prefetch = usePrefetchConversation();

  if (list.isPending) {
    return <Loading label="Loading conversations" />;
  }
  if (!list.data) {
    return <LoadError error={list.error} onRetry={() => void list.refetch()} />;
  }
  const items = list.data.pages.flatMap((page) => page.items);
  if (items.length === 0) {
    return <EmptyPanel title="No conversations yet">Start one with New chat.</EmptyPanel>;
  }

  return (
    <>
      <ul className={`${styles.list} stagger`}>
        {items.map((item) => (
          <li key={item.id}>
            <Link
              to={`/operator/${item.id}`}
              className={styles.item}
              onPointerEnter={() => prefetch(item.id)}
              onFocus={() => prefetch(item.id)}
              aria-current={item.id === currentId ? "page" : undefined}
            >
              <span className={styles.title}>{item.title || "New conversation"}</span>
              <span className={styles.meta}>
                <ScopeChip scope={item.scope} />
                <When at={item.updated_at} />
              </span>
            </Link>
          </li>
        ))}
      </ul>
      {list.hasNextPage && (
        <div className={styles.more}>
          <Button
            variant="link"
            onClick={() => void list.fetchNextPage()}
            disabledReason={list.isFetchingNextPage ? "Loading…" : undefined}
          >
            Show older
          </Button>
          {list.isFetchNextPageError && (
            <LoadError error={list.error} onRetry={() => void list.fetchNextPage()} />
          )}
        </div>
      )}
    </>
  );
}
