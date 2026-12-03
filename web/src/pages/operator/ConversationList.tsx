/**
 * The left column of the Operator page: every conversation, newest first, grouped by day under
 * stitched bands, each with a stitched tile of what it is about (a host's machine, or the fleet).
 * The open one's tile turns red and a red thread runs down its highlight, which slides from row to
 * row. Words narrow the list to the conversations whose title or host match.
 * A conversation being deleted folds away; one that appears rises in.
 */
import { useState } from "react";
import { useSlidingIndicator } from "../../ui/useSlidingIndicator";
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Button } from "../../ui/kit";
import { StitchBand, StitchedTile } from "../../ui/Stitch";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { useScopeIcon, When } from "./bits";
import { useConversationList, usePrefetchConversation } from "./data";
import { useLeaving, withLeaving } from "./leaving";
import { scopeLabel } from "./tone";
import styles from "./ConversationList.module.css";

type Item = Schemas["ConversationSummaryDto"];

/** "Today", "Yesterday", "This week" or "Earlier" for a time. */
export function dayGroup(at: string, now = new Date()): string {
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const t = new Date(at).getTime();
  if (t >= start) return "Today";
  if (t >= start - 86_400_000) return "Yesterday";
  if (t >= start - 6 * 86_400_000) return "This week";
  return "Earlier";
}

function groups(items: readonly Item[]): { label: string; items: Item[] }[] {
  const out: { label: string; items: Item[] }[] = [];
  for (const item of items) {
    const label = dayGroup(item.updated_at);
    const last = out.at(-1);
    if (last?.label === label) last.items.push(item);
    else out.push({ label, items: [item] });
  }
  return out;
}

/** Whether a conversation matches the words typed in the filter. */
export function matches(item: Item, q: string): boolean {
  const words = q.trim().toLowerCase();
  if (!words) return true;
  return `${item.title} ${scopeLabel(item.scope)}`.toLowerCase().includes(words);
}

/** Lists conversations with their scope and when they were last used; `q` narrows them. */
export function ConversationList({
  currentId,
  q = "",
}: {
  currentId: string | undefined;
  q?: string;
}) {
  const list = useConversationList();
  const iconOf = useScopeIcon();
  const prefetch = usePrefetchConversation();
  const leaving = useLeaving();
  // The open conversation's highlight slides from row to row instead of jumping.
  const track = useSlidingIndicator<HTMLDivElement>('a[aria-current="page"]', currentId);
  // Conversations seen on first draw; any that appear later rise in.
  const [known, setKnown] = useState<Set<string> | null>(null);
  const all = withLeaving(list.data?.pages.flatMap((page) => page.items) ?? [], leaving);
  if (list.data && known === null) setKnown(new Set(all.map((i) => i.id)));
  const items = all.filter((i) => matches(i, q));

  if (list.isPending) return <Loading label="Loading conversations" />;
  if (!list.data) return <LoadError error={list.error} onRetry={() => void list.refetch()} />;
  if (all.length === 0) {
    return <EmptyPanel title="No conversations yet">Start one with New chat.</EmptyPanel>;
  }
  if (items.length === 0) {
    return (
      <EmptyPanel title="Nothing matches">
        No loaded conversation has those words in its title or host.
      </EmptyPanel>
    );
  }

  return (
    <div ref={track} className={styles.track}>
      {groups(items).map((group) => (
        <section key={group.label} className={styles.group} aria-label={group.label}>
          <h3 className={styles.day}>
            <StitchBand />
            {group.label}
          </h3>
          <ul className={styles.list}>
            {group.items.map((item) => {
              const current = item.id === currentId;
              return (
                <li
                  key={item.id}
                  className={styles.row}
                  data-leaving={leaving.has(item.id) || undefined}
                  data-new={(known && !known.has(item.id)) || undefined}
                >
                  <div className={styles.fold}>
                    <Link
                      to={`/operator/${item.id}`}
                      className={styles.item}
                      onPointerEnter={() => prefetch(item.id)}
                      onFocus={() => prefetch(item.id)}
                      aria-current={current ? "page" : undefined}
                    >
                      <span className={styles.mark}>
                        <StitchedTile
                          tone={current ? "red" : "soft"}
                          label={scopeLabel(item.scope)}
                        >
                          <Icon name={iconOf(item.scope)} size={16} />
                        </StitchedTile>
                      </span>
                      <span className={styles.title}>{item.title || "New conversation"}</span>
                      <span className={styles.meta}>
                        <span>{scopeLabel(item.scope)}</span>
                        <When at={item.updated_at} />
                      </span>
                    </Link>
                  </div>
                </li>
              );
            })}
          </ul>
        </section>
      ))}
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
    </div>
  );
}
