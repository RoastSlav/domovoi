/** The outcome line under a control: what happened, or why it did not, in plain words. */
import { useState } from "react";
import { Collapse } from "../../ui/Collapse";
import { Icon } from "../../ui/icons";
import { describeError } from "../../ui/states";
import styles from "./Actions.module.css";

type Outcome = { isSuccess: boolean; isError: boolean; error: unknown };

type Line = { kind: "good" | "bad"; text: string };

/**
 * Shows the success text after a mutation lands, or its error through `describeError`. The line
 * opens and closes like any other content, so nothing below it jumps, and it keeps its last words
 * on screen while it closes.
 */
export function Result({ of, success }: { of: Outcome; success: string }) {
  const current: Line | null = of.isError
    ? { kind: "bad", text: describeError(of.error) }
    : of.isSuccess
      ? { kind: "good", text: success }
      : null;
  const [last, setLast] = useState<Line | null>(current);
  if (current && (current.kind !== last?.kind || current.text !== last.text)) {
    setLast(current);
  }
  const line = current ?? last;

  return (
    <Collapse open={current !== null}>
      {line && (
        <p
          className={`${styles.result} ${styles[line.kind]}`}
          role={line.kind === "bad" ? "alert" : "status"}
        >
          <Icon name={line.kind === "bad" ? "alert" : "ok"} draw={line.kind === "good"} />
          {line.text}
        </p>
      )}
    </Collapse>
  );
}
