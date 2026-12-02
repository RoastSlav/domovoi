/**
 * Deleting a conversation. The confirm opens out of the Delete button itself, as a small card
 * hanging from it (it grows from the button, nothing else on the page moves). Escape or a click
 * elsewhere closes it. Confirming folds the conversation's row out of the list while the hub
 * deletes it, then the page returns to the list; a refused delete unfolds the row and says why.
 * The audit row stays.
 */
import { useQueryClient, type InfiniteData } from "@tanstack/react-query";
import { useEffect, useId, useRef, useState } from "react";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Button, RowButton } from "../../ui/kit";
import { describeError } from "../../ui/states";
import { FOLD_MS, operatorKeys, useDeleteConversation } from "./data";
import { setLeaving } from "./leaving";
import styles from "./DeleteConversation.module.css";

type Props = {
  id: string;
  /** Set while an answer is written: the hub refuses to delete then. */
  answering: boolean;
  onDeleted: () => void;
};

/** The Delete button with its confirm attached. */
export function DeleteConversation({ id, answering, onDeleted }: Props) {
  const [open, setOpen] = useState(false);
  const [failed, setFailed] = useState<unknown>(null);
  const remove = useDeleteConversation(id);
  const client = useQueryClient();
  const wrap = useRef<HTMLDivElement>(null);
  const cardId = useId();

  // The safe choice takes focus; Escape (focus back on Delete) or a click outside closes it.
  useEffect(() => {
    if (!open) return undefined;
    wrap.current?.querySelector<HTMLButtonElement>("[data-keep]")?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      setOpen(false);
      wrap.current?.querySelector<HTMLButtonElement>("button")?.focus();
    };
    const onDown = (e: PointerEvent) => {
      if (!wrap.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("keydown", onKey);
    document.addEventListener("pointerdown", onDown);
    return () => {
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("pointerdown", onDown);
    };
  }, [open]);

  const confirm = () => {
    setFailed(null);
    // Remember the row and its place, so it folds away there even if the list reloads.
    const pages = client.getQueryData<InfiniteData<Schemas["ConversationPage"]>>(operatorKeys.list);
    const items = pages?.pages.flatMap((p) => p.items) ?? [];
    const index = items.findIndex((i) => i.id === id);
    setLeaving(id, index < 0 ? null : { item: items[index]!, index });
    remove.mutate(undefined, {
      // Leave once the row has folded away, so the fold is seen before the page changes.
      onSuccess: () => window.setTimeout(onDeleted, FOLD_MS),
      onError: (error) => {
        setLeaving(id, null);
        setFailed(error);
      },
    });
  };

  return (
    <div ref={wrap} className={styles.wrap}>
      <RowButton
        className={styles.trigger}
        aria-label="Delete this conversation…"
        aria-expanded={open}
        aria-controls={cardId}
        onClick={() => {
          setFailed(null);
          setOpen(!open);
        }}
        disabledReason={answering ? "An answer is being written; stop it first." : undefined}
      >
        <Icon name="trash" size={16} />
      </RowButton>
      {open && (
        <div id={cardId} className={styles.card} role="group" aria-label="Confirm delete">
          <p>Delete this conversation for good?</p>
          <small>The audit log keeps a record that it existed.</small>
          <div className={styles.actions}>
            <Button variant="link" data-keep="" onClick={() => setOpen(false)}>
              Keep it
            </Button>
            <Button
              variant="danger"
              icon="close"
              onClick={confirm}
              disabledReason={remove.isPending ? "Deleting…" : undefined}
            >
              Delete for good
            </Button>
          </div>
          {failed ? (
            <p className={styles.error} role="alert">
              {describeError(failed)}
            </p>
          ) : null}
        </div>
      )}
    </div>
  );
}
