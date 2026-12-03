/**
 * One host in a job: its latest attempt's state and times, why it failed in the hub's words, and
 * Retry or Cancel where the hub allows them. Earlier attempts are listed under it.
 */
import { PopOnChange } from "../../ui/PopOnChange";
import { useState, type FormEvent } from "react";
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Hanging } from "../../ui/Hanging";
import { Button, Tag } from "../../ui/kit";
import { StitchedTile } from "../../ui/Stitch";
import { Icon } from "../../ui/icons";
import { Result } from "../incidents/Result";
import { Time } from "../incidents/Time";
import { ConfirmFields, EMPTY, confirmMissing, type Entered } from "./ConfirmFields";
import { sentenceCase } from "../operations/tone";
import { usePackageCommands } from "./queries";
import { targetActions, targetDone, targetLook } from "./tone";
import styles from "./Packages.module.css";

type Job = Schemas["InstallJobDto"];
type Target = Schemas["InstallTargetDto"];

function Retry({ job, target, off }: { job: Job; target: Target; off?: string }) {
  const { retry } = usePackageCommands();
  const [entered, setEntered] = useState<Entered>(EMPTY);
  const missing = confirmMissing(job.name, entered);
  const submit = (event: FormEvent, close: () => void) => {
    event.preventDefault();
    if (missing) return;
    retry.mutate(
      {
        job: job.id,
        host: target.host_id,
        body: {
          plan_hash: target.plan_hash,
          confirm_text: entered.typed,
          password: entered.password,
        },
      },
      { onSuccess: () => (setEntered(EMPTY), close()) },
    );
  };
  return (
    <Hanging label="Retry…" icon="refresh" cardLabel="Retry on this host" disabledReason={off}>
      {(close) => (
        <form className={styles.hangForm} onSubmit={(e) => submit(e, close)}>
          <p className={styles.hangTitle}>Try again on {target.host_name}?</p>
          <p className={styles.soft}>
            {target.status === "outcome_unknown"
              ? "Nobody knows whether the last attempt worked. Check the host first: a retry is a new attempt."
              : "A retry is a new attempt with a new approval; the hub checks the plan for this host again."}
          </p>
          <ConfirmFields
            name={job.name}
            entered={entered}
            onChange={setEntered}
            why="A retry is approved with your password, every time."
          />
          <div className={styles.hangActions}>
            <Button variant="link" onClick={close}>
              Back
            </Button>
            <Button
              type="submit"
              variant="primary"
              icon="refresh"
              disabledReason={retry.isPending ? "Approving…" : missing}
            >
              Approve the retry
            </Button>
          </div>
          <Result of={retry} success="Approved." />
        </form>
      )}
    </Hanging>
  );
}

/** One attempt's times in a line. */
function timesLine(t: Target) {
  if (t.finished_at)
    return (
      <>
        Finished <Time at={t.finished_at} />
      </>
    );
  if (t.started_at)
    return (
      <>
        Started <Time at={t.started_at} />
      </>
    );
  return (
    <>
      Must start by <Time at={t.expires_at} exact />
    </>
  );
}

/** A host's card: its attempts, newest first, with the actions on the latest. */
export function TargetCard({
  job,
  attempts,
  packagesOn,
}: {
  job: Job;
  attempts: Target[];
  packagesOn: boolean;
}) {
  const { cancel } = usePackageCommands();
  const latest = attempts[attempts.length - 1]!;
  const look = targetLook(latest.status);
  const can = targetActions(latest.status);
  const earlier = attempts.slice(0, -1).reverse();
  const off = packagesOn ? undefined : "Packages are switched off on this hub (Settings).";
  return (
    <li className={styles.target} data-tone={look.tone}>
      <StitchedTile tone={look.tone} label={`${latest.host_name}: ${look.label}`}>
        <Icon name={look.icon} size={18} />
      </StitchedTile>
      <div className={styles.copyText}>
        <Link className={styles.copyTitle} to={`/packages?host=${latest.host_name}`}>
          {latest.host_name}
        </Link>
        <span className={styles.tags}>
          <PopOnChange value={look.label}>
            <Tag tone={look.tone} icon={look.icon}>
              {look.label}
            </Tag>
          </PopOnChange>
          {attempts.length > 1 && <span className={styles.soft}>attempt {latest.attempt}</span>}
          <span className={styles.soft}>{timesLine(latest)}</span>
        </span>
        {latest.failure && (
          <span className={styles.failure}>
            {sentenceCase(latest.failure.message)}{" "}
            <code className={styles.mono}>{latest.failure.code}</code>
          </span>
        )}
        {targetDone(latest.status) &&
          !latest.outputs_confirmed &&
          latest.status === "succeeded" && (
            <span className={styles.soft}>
              The reply was lost; the result comes from the agent's own journal.
            </span>
          )}
        {latest.privilege_boundary === "not_in_effect" && (
          <span className={styles.caution}>
            <Icon name="alert" size={14} />
            The agent runs as root here: no separate account protects the host.
          </span>
        )}
        {earlier.length > 0 && (
          <ul className={styles.attempts} aria-label="Earlier attempts">
            {earlier.map((a) => (
              <li key={a.id}>
                Attempt {a.attempt}: {targetLook(a.status).label}
                {a.failure && <code className={styles.mono}> {a.failure.code}</code>}
              </li>
            ))}
          </ul>
        )}
        <Result of={cancel} success="Cancelled." />
      </div>
      <div className={styles.targetActions}>
        {can.cancel && (
          <Button
            icon="close"
            onClick={() => cancel.mutate({ job: job.id, host: latest.host_id })}
            disabledReason={cancel.isPending ? "Cancelling…" : undefined}
          >
            Cancel
          </Button>
        )}
        {can.retry && <Retry job={job} target={latest} off={off} />}
      </div>
    </li>
  );
}
