/**
 * The line under a switched section's heading: what off means, or what on still needs. It folds
 * open and shut rather than appearing, keeps its last words while folding shut, and a change of
 * words fades in place.
 */
import { useState } from "react";
import { Collapse } from "../../ui/Collapse";
import { Icon } from "../../ui/icons";
import styles from "./Settings.module.css";

/** One status: "off" in the soft colour, "needs" in ochre. */
export type Status = { tone: "off" | "needs"; text: string };

/** The line; `status` null folds it away. */
export function StatusLine({ status }: { status: Status | null }) {
  const [last, setLast] = useState(status);
  if (status && (status.text !== last?.text || status.tone !== last.tone)) setLast(status);
  const shown = status ?? last;
  return (
    <Collapse open={status !== null}>
      {shown && (
        <p key={shown.text} className={styles.status} data-tone={shown.tone} role="status">
          <Icon name={shown.tone === "needs" ? "alert" : "info"} size={13} />
          {shown.text}
        </p>
      )}
    </Collapse>
  );
}
