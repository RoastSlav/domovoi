/**
 * An id the owner can quote: the last eight characters of a UUIDv7 (the part that differs between
 * ids) in mono. Clicking it unfolds the full id in place, with Copy beside it; clicking again or
 * Escape folds it back. Both parts grow and fade by width, so the line it sits on does not jump.
 */
import { useState, type KeyboardEvent } from "react";
import { CopyButton } from "./CopyButton";
import styles from "./ShortId.module.css";

const TAIL = 8;

/** The full `id` as its last eight characters; `what` names it for screen readers ("Incident"). */
export function ShortId({ id, what }: { id: string; what: string }) {
  const [open, setOpen] = useState(false);
  const head = id.slice(0, -TAIL);
  const tail = id.slice(-TAIL);
  const onKeyDown = (event: KeyboardEvent<HTMLSpanElement>) => {
    if (event.key !== "Escape" || !open) return;
    event.stopPropagation();
    setOpen(false);
    event.currentTarget.querySelector("button")?.focus();
  };
  return (
    <span className={styles.root} data-open={open || undefined} onKeyDown={onKeyDown}>
      <button
        type="button"
        className={styles.toggle}
        aria-expanded={open}
        aria-label={`${what} id ${open ? id : `${id.slice(0, TAIL)}-…`}, ${open ? "collapse" : "expand"}`}
        onClick={() => setOpen((o) => !o)}
      >
        <span className={styles.head} aria-hidden="true">
          <span className={styles.headText}>{head}</span>
        </span>
        <span className={styles.tail} aria-hidden="true">
          {open ? tail : `…${tail}`}
        </span>
      </button>
      <span className={styles.copy} inert={!open}>
        <span className={styles.copyInner}>
          <CopyButton text={id} label={`Copy the ${what.toLowerCase()} id`} variant="link" />
        </span>
      </span>
    </span>
  );
}
