/** Work on this incident: its operations and their state, and a way to investigate again. */
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Button, Panel, SectionHeading, StatusText } from "../../ui/kit";
import { useIncidentCommands, useNoModel } from "./queries";
import { Result } from "./Result";
import { operationDone, operationLook, triageLook } from "./tone";
import { Time } from "./Time";
import styles from "./Sections.module.css";

type Detail = Schemas["IncidentDetail"];

function investigateBlocked(
  detail: Detail,
  pending: boolean,
  noModel: boolean,
): string | undefined {
  if (noModel) {
    return "The model is not set up on this hub, so there is nobody to investigate.";
  }
  if (pending) {
    return "The investigation is running. This can take a few minutes.";
  }
  if (detail.blind) {
    return "The check cannot read what it watches, so an investigation has nothing to add. Follow the fix in Evidence.";
  }
  if (detail.operations.some((op) => op.kind === "investigate" && !operationDone(op.status))) {
    return "An investigation is already running for this incident.";
  }
  return undefined;
}

/** The operations attached to the incident, newest first, each linking to its page. */
export function WorkSection({ detail }: { detail: Detail }) {
  const { triage } = useIncidentCommands(detail.incident.id);
  const noModel = useNoModel(detail.incident.id);
  const outcome = triage.data ? triageLook(triage.data.kind) : null;

  return (
    <section aria-labelledby="work-title">
      <SectionHeading
        id="work-title"
        note={detail.operations.length ? `${detail.operations.length}` : undefined}
      >
        Work
      </SectionHeading>
      <Panel className={styles.card}>
        {detail.operations.length === 0 ? (
          <p className={styles.soft}>No operations on this incident yet.</p>
        ) : (
          <ul className={`${styles.ops} stagger`}>
            {detail.operations.map((op) => {
              const look = operationLook(op.status);
              return (
                <li key={op.id}>
                  <Link to={`/operations/${op.id}`} className={styles.opGoal}>
                    {op.goal}
                  </Link>
                  <StatusText tone={look.tone} icon={look.icon}>
                    {look.label}
                  </StatusText>
                  <span className={styles.soft}>
                    {op.resolution ? (
                      <>
                        {op.resolution.verified ? "Fix verified, " : "Fix not verified, "}
                        <Time at={op.resolution.ended_at} />
                      </>
                    ) : (
                      <>
                        Started <Time at={op.started_at ?? op.created_at} />
                      </>
                    )}
                  </span>
                </li>
              );
            })}
          </ul>
        )}
        <div className={styles.investigate}>
          <Button
            icon="operator"
            onClick={() => triage.mutate()}
            disabledReason={investigateBlocked(detail, triage.isPending, noModel)}
          >
            {triage.isPending ? "Investigating…" : "Investigate again"}
          </Button>
          <span className={styles.soft}>
            Reads the host again and writes a new report. It never changes anything.
          </span>
        </div>
        <div aria-live="polite">
          {outcome && triage.data ? (
            <p className={styles.triage}>
              <StatusText tone={outcome.tone} icon={outcome.icon}>
                {outcome.label}
              </StatusText>
              {triage.data.reason && <span className={styles.soft}>{triage.data.reason}</span>}
            </p>
          ) : (
            <Result of={triage} success="Investigation finished." />
          )}
        </div>
      </Panel>
    </section>
  );
}
