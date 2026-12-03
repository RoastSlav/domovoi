/**
 * A secret is never shown. Its control is a box the size of any field that reads Saved or Not
 * set, with what pressing it does at its end; pressing it turns the box into a password field.
 * Typing a new value is the change; emptying the field again undoes it. Clearing a saved secret
 * is the row's own button, beside the box.
 */
import { useState } from "react";
import { Icon } from "../../ui/icons";
import { RowButton } from "../../ui/kit";
import { isSecretOp, type Draft, type Json } from "./model";
import styles from "./Settings.module.css";

/** Whether a secret has a saved value. */
export const secretIsSet = (saved: Json | undefined) => saved !== undefined && saved !== null;

/** The secret's control. */
export function SecretControl({
  id,
  saved,
  draft,
  locked,
  describedBy,
  onChange,
  onUndo,
}: {
  id: string;
  saved: Json | undefined;
  draft: Draft | undefined;
  locked: boolean;
  describedBy: string;
  onChange: (next: Draft) => void;
  onUndo: () => void;
}) {
  const [editing, setEditing] = useState(false);
  const isSet = secretIsSet(saved);
  const typed = draft && isSecretOp(draft) && "set" in draft ? draft.set : "";
  const clearing = Boolean(draft && isSecretOp(draft) && "clear" in draft);

  if (editing || typed) {
    return (
      <span className={styles.box}>
        <input
          id={id}
          type="password"
          autoComplete="off"
          autoFocus
          value={typed}
          placeholder={isSet ? "The new value" : "Paste it here"}
          aria-describedby={describedBy}
          onChange={(e) => (e.target.value ? onChange({ set: e.target.value }) : onUndo())}
          onBlur={() => !typed && setEditing(false)}
        />
      </span>
    );
  }

  const tone = clearing ? "clear" : isSet ? "set" : "none";
  const inner = (
    <>
      <span className={styles.secretState} data-state={tone}>
        <Icon name={clearing ? "trash" : isSet ? "check" : "key"} />
        {clearing ? "Will be cleared" : isSet ? "Saved" : "Not set"}
      </span>
      {!locked && !clearing && (
        <span className={styles.secretVerb}>{isSet ? "Replace" : "Set"}</span>
      )}
    </>
  );
  if (locked || clearing) {
    return (
      <span className={styles.box} data-static="" id={id} aria-describedby={describedBy}>
        {inner}
      </span>
    );
  }
  return (
    <RowButton
      id={id}
      className={`${styles.box} ${styles.secretButton}`}
      aria-describedby={describedBy}
      onClick={() => setEditing(true)}
    >
      {inner}
    </RowButton>
  );
}
