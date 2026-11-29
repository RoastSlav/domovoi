/** Deleting a conversation, with a confirm step in place. The audit row stays. */
import { useState } from "react";
import { Button } from "../../ui/kit";
import { describeError } from "../../ui/states";
import { useDeleteConversation } from "./data";
import styles from "./DeleteConversation.module.css";

type Props = {
  id: string;
  /** Set while an answer is written: the hub refuses to delete then. */
  answering: boolean;
  onDeleted: () => void;
};

/** A Delete button that asks once more before deleting for good. */
export function DeleteConversation({ id, answering, onDeleted }: Props) {
  const [confirming, setConfirming] = useState(false);
  const remove = useDeleteConversation(id);

  if (!confirming) {
    return (
      <Button
        icon="close"
        onClick={() => setConfirming(true)}
        disabledReason={answering ? "An answer is being written; stop it first." : undefined}
      >
        Delete
      </Button>
    );
  }

  return (
    <div className={styles.confirm} role="group" aria-label="Confirm delete">
      <span>Delete this conversation for good?</span>
      <Button
        variant="primary"
        onClick={() => remove.mutate(undefined, { onSuccess: onDeleted })}
        disabledReason={remove.isPending ? "Deleting…" : undefined}
      >
        Delete for good
      </Button>
      <Button onClick={() => setConfirming(false)}>Keep it</Button>
      {remove.isError && (
        <span className={styles.error} role="alert">
          {describeError(remove.error)}
        </span>
      )}
    </div>
  );
}
