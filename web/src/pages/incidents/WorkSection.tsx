/**
 * Work on this incident: its operations as rows with their stitched state tile (a row opens its
 * operation), and a way to investigate again that shows the work while it runs.
 */
import { useState } from "react";
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Button, Panel, SectionHeading, StatusText, Tag } from "../../ui/kit";
import { StitchedTile } from "../../ui/Stitch";
import { WorkingLine } from "../operator/Thread";
import { useIncidentCommands, useNoModel } from "./queries";
import { Result } from "./Result";
import { operationDone, operationLook, triageLook } from "./tone";
import { Time } from "./Time";
import work from "./Work.module.css";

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

/** The operations attached to the incident, newest first, each opening its page. */
export function WorkSection({ detail }: { detail: Detail }) {
  const { triage } = useIncidentCommands(detail.incident.id);
  const noModel = useNoModel(detail.incident.id);
  const outcome = triage.data ? triageLook(triage.data.kind) : null;
  const [since, setSince] = useState<string | null>(null);
  const blocked = investigateBlocked(detail, triage.isPending, noModel);

  return (
    <section aria-labelledby="work-title">
      <SectionHeading
        id="work-title"
        note={detail.operations.length ? `${detail.operations.length}` : undefined}
      >
        Work
      </SectionHeading>
      <Panel className={work.panel}>
        {detail.operations.length === 0 ? (
          <p className={work.empty}>No operations on this incident yet.</p>
        ) : (
          <ul className={`${work.ops} stagger`}>
            {detail.operations.map((op) => {
              const look = operationLook(op.status);
              return (
                <li key={op.id} data-tone={look.tone}>
                  <StitchedTile tone={look.tone} label={look.label}>
                    <Icon name={look.icon} size={18} />
                  </StitchedTile>
                  <div className={work.opBody}>
                    <Link to={`/operations/${op.id}`} className={work.opGoal}>
                      {op.goal}
                    </Link>
                    <span className={work.opMeta}>
                      <Tag tone={look.tone} icon={look.icon} outline>
                        {look.label}
                      </Tag>
                      {op.resolution ? (
                        <span>
                          {op.resolution.verified ? "Fix verified" : "Fix not verified"} ·{" "}
                          <Time at={op.resolution.ended_at} />
                        </span>
                      ) : (
                        <span>
                          Started <Time at={op.started_at ?? op.created_at} />
                        </span>
                      )}
                    </span>
                  </div>
                  <Icon name="chevron" className={work.chevron} />
                </li>
              );
            })}
          </ul>
        )}
        <div className={work.investigate}>
          {triage.isPending && since ? (
            <WorkingLine
              since={since}
              doing="Investigating: reading the host and writing a report"
            />
          ) : (
            <span className={work.soft}>
              Reads the host again and writes a new report. It never changes anything.
            </span>
          )}
          <Button
            icon="operator"
            onClick={() => {
              setSince(new Date().toISOString());
              triage.mutate();
            }}
            disabledReason={blocked}
          >
            Investigate again
          </Button>
          <div aria-live="polite" className={work.result}>
            {outcome && triage.data ? (
              <p className={work.outcome}>
                <StatusText tone={outcome.tone} icon={outcome.icon}>
                  {outcome.label}
                </StatusText>
                {triage.data.reason && <span className={work.soft}>{triage.data.reason}</span>}
              </p>
            ) : (
              <Result of={triage} success="Investigation finished." />
            )}
          </div>
        </div>
      </Panel>
    </section>
  );
}
