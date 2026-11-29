/**
 * A finding from a host's first scan waits on a person: it is a problem (it stays an incident and
 * is investigated) or it is expected (a known condition is made and the incident closes).
 */
import { useState, type FormEvent } from "react";
import type { Schemas } from "../../api/client";
import { Button, Panel } from "../../ui/kit";
import { PERIODS, RuleFields, ruleBlocked } from "./DismissForm";
import { useIncidentCommands } from "./queries";
import { Result } from "./Result";
import { isGuardedCheck } from "./tone";
import styles from "./IncidentPage.module.css";
import form from "./Actions.module.css";

/** The decision panel shown at the top of an undecided first-scan incident. */
export function FirstScanDecision({ incident }: { incident: Schemas["IncidentSummary"] }) {
  const { decide } = useIncidentCommands(incident.id);
  const [expected, setExpected] = useState(false);
  const [note, setNote] = useState("");
  const [minutes, setMinutes] = useState<number>(PERIODS[0].minutes);
  const [password, setPassword] = useState("");
  const blocked = ruleBlocked(incident.target);
  const guarded = isGuardedCheck(incident.check);

  const missing =
    note.trim().length === 0
      ? "Write why this is expected."
      : note.length > 500
        ? "Keep the note to 500 characters."
        : guarded && !password
          ? "Enter your password."
          : undefined;

  const submitExpected = (event: FormEvent) => {
    event.preventDefault();
    if (!missing) {
      decide.mutate({
        decision: "expected",
        note: note.trim(),
        expires_in_minutes: minutes,
        password: guarded ? password : null,
      });
    }
  };

  return (
    <Panel level={2} as="section" className={styles.firstScan} aria-labelledby="first-scan-title">
      <h2 id="first-scan-title" className={styles.panelTitle}>
        Found on this host&rsquo;s first scan
      </h2>
      <p className={styles.soft}>
        Nothing from a first scan is ignored by itself. Decide whether this is a problem or
        something this host is meant to do.
      </p>
      <div className={form.row}>
        <Button
          variant="primary"
          icon="alert"
          onClick={() => {
            setExpected(false);
            decide.mutate({ decision: "problem" });
          }}
          disabledReason={decide.isPending ? "Saving your decision…" : undefined}
        >
          It is a problem
        </Button>
        <Button
          icon="ok"
          aria-expanded={expected}
          onClick={() => setExpected(!expected)}
          disabledReason={blocked}
        >
          It is expected…
        </Button>
      </div>
      {expected && (
        <form className={form.form} onSubmit={submitExpected} aria-label="Mark as expected">
          <label className={form.field}>
            <span>Why is this expected?</span>
            <textarea
              rows={2}
              maxLength={500}
              value={note}
              onChange={(e) => setNote(e.target.value)}
            />
          </label>
          <RuleFields
            check={incident.check}
            minutes={minutes}
            password={password}
            onMinutes={setMinutes}
            onPassword={setPassword}
          />
          <div className={form.formActions}>
            <Button
              type="submit"
              variant="primary"
              icon="ok"
              disabledReason={decide.isPending ? "Saving your decision…" : missing}
            >
              Mark as expected
            </Button>
            <Button variant="link" onClick={() => setExpected(false)}>
              Cancel
            </Button>
          </div>
        </form>
      )}
      <div aria-live="polite">
        <Result of={decide} success="Decision saved." />
      </div>
    </Panel>
  );
}
