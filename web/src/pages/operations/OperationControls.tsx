/** Pause, resume and cancel: the operation's own controls, each legal only where the hub allows. */
import { useState, type FormEvent } from "react";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Button } from "../../ui/kit";
import { Result } from "../incidents/Result";
import { useOperationCommands } from "./queries";
import { budgetWord, operationDone } from "./tone";
import styles from "./OperationPage.module.css";

type Summary = Schemas["OperationSummaryDto"];
type Limits = Schemas["BudgetLimitsDto"];
type Open = "resume" | "cancel" | null;

/** The API's name for a budget that `pause_reason.exhausted` reports, and its current limit. */
function spentBudget(op: Summary, limits: Limits): { kind: string; limit: number } | null {
  const kind = op.pause_reason?.type === "budget" ? op.pause_reason.exhausted : null;
  if (!kind) return null;
  const field: Record<string, keyof Limits> = {
    model_turns: "model_turns",
    evidence_requests: "evidence_requests",
    executions: "executions",
    cycles: "cycles",
    wall_time: "wall_seconds",
    tokens: "tokens",
    cost: "cost_micros",
  };
  const key = field[kind];
  return { kind, limit: (key && limits[key]) || 0 };
}

/** The controls row and the form of whichever control is open. */
export function OperationControls({ operation, limits }: { operation: Summary; limits: Limits }) {
  const { pause, resume, cancel } = useOperationCommands(operation.id);
  const [open, setOpen] = useState<Open>(null);
  const [shown, setShown] = useState<Exclude<Open, null>>("cancel");
  if (open && open !== shown) setShown(open);
  const [raise, setRaise] = useState("");
  const [reason, setReason] = useState("");
  const reset = () => [pause, resume, cancel].forEach((m) => m.reset());

  const done = operationDone(operation.status);
  const paused = operation.status === "paused";
  const spent = paused ? spentBudget(operation, limits) : null;
  const raiseTo = Number(raise);
  const raiseMissing =
    spent && !(Number.isInteger(raiseTo) && raiseTo > spent.limit)
      ? `Enter a limit above ${spent.limit}.`
      : undefined;

  const doResume = (event?: FormEvent) => {
    event?.preventDefault();
    if (raiseMissing) return;
    reset();
    resume.mutate(spent ? [{ kind: spent.kind, limit: raiseTo }] : [], {
      onSuccess: () => setOpen(null),
    });
  };
  const doCancel = (event: FormEvent) => {
    event.preventDefault();
    reset();
    cancel.mutate(reason.trim() || null, { onSuccess: () => setOpen(null) });
  };

  if (done) return null;
  return (
    <div className={styles.controls}>
      <div className={styles.controlRow}>
        {paused ? (
          <Button
            variant="primary"
            icon="play"
            aria-expanded={spent ? open === "resume" : undefined}
            onClick={() => (spent ? setOpen(open === "resume" ? null : "resume") : doResume())}
            disabledReason={resume.isPending ? "Resuming…" : undefined}
          >
            {spent ? "Resume…" : "Resume"}
          </Button>
        ) : (
          <Button
            icon="pause"
            onClick={() => {
              reset();
              setOpen(null);
              pause.mutate();
            }}
            disabledReason={
              pause.isPending
                ? "Pausing…"
                : operation.status === "queued"
                  ? "It has not started yet; cancel it instead."
                  : undefined
            }
          >
            Pause
          </Button>
        )}
        <Button
          variant="danger"
          icon="close"
          aria-expanded={open === "cancel"}
          onClick={() => {
            reset();
            setOpen(open === "cancel" ? null : "cancel");
          }}
        >
          Cancel operation…
        </Button>
      </div>

      <Collapse open={open !== null}>
        {shown === "resume" && spent ? (
          <form className={styles.form} onSubmit={doResume} aria-label="Resume with a higher limit">
            <label className={styles.field}>
              <span>
                New limit for {budgetWord(spent.kind)} (now {spent.limit})
              </span>
              <input
                type="number"
                inputMode="numeric"
                min={spent.limit + 1}
                value={raise}
                onChange={(e) => setRaise(e.target.value)}
              />
              <small>Its {budgetWord(spent.kind)} budget is spent; raise it to go on.</small>
            </label>
            <div className={styles.formActions}>
              <Button
                type="submit"
                variant="primary"
                icon="play"
                disabledReason={resume.isPending ? "Resuming…" : raiseMissing}
              >
                Raise and resume
              </Button>
              <Button variant="link" onClick={() => setOpen(null)}>
                Back
              </Button>
            </div>
          </form>
        ) : (
          <form className={styles.form} onSubmit={doCancel} aria-label="Cancel the operation">
            <label className={styles.field}>
              <span>Why? (optional)</span>
              <textarea
                rows={2}
                maxLength={500}
                value={reason}
                onChange={(e) => setReason(e.target.value)}
              />
              <small>
                Its open steps stop. An action already sent to a host is not recalled; its result is
                still recorded.
              </small>
            </label>
            <div className={styles.formActions}>
              <Button
                type="submit"
                variant="danger"
                icon="close"
                disabledReason={cancel.isPending ? "Cancelling…" : undefined}
              >
                Cancel operation
              </Button>
              <Button variant="link" onClick={() => setOpen(null)}>
                Keep it running
              </Button>
            </div>
          </form>
        )}
      </Collapse>

      <div aria-live="polite">
        <Result of={pause} success="Paused. Nothing new starts until you resume it." />
        <Result of={resume} success="Resumed." />
        <Result of={cancel} success="Cancelled." />
      </div>
    </div>
  );
}
