/**
 * Content that opens and closes by animating its real height, so whatever sits below moves
 * smoothly instead of jumping. It keeps the content on screen until it has finished closing.
 */
import { useState, type ReactNode, type TransitionEvent } from "react";
import styles from "./Collapse.module.css";

/** Shows `children` when `open`, growing to their height; closing shrinks them away first. */
export function Collapse({ open, children }: { open: boolean; children: ReactNode }) {
  const [present, setPresent] = useState(open);
  if (open && !present) {
    setPresent(true);
  }

  const settled = (event: TransitionEvent<HTMLDivElement>) => {
    if (event.target === event.currentTarget && event.propertyName === "height" && !open) {
      setPresent(false);
    }
  };

  return (
    <div
      className={styles.collapse}
      data-collapse=""
      data-open={open || undefined}
      onTransitionEnd={settled}
      inert={!open}
    >
      <div className={styles.inner}>{present && children}</div>
    </div>
  );
}
