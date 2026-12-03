/** Home's "Work in progress": operations that are running and do not wait on the owner. */
import type { Schemas } from "../../api/client";
import { SectionHeading } from "../../ui/kit";
import { RowList } from "../attention/AttentionRow";
import { hostNamer, operationHost, useOperationDetails } from "../attention/data";
import { ago } from "../attention/format";
import { Row } from "../attention/Row";
import { operationLook } from "../attention/tone";

type Operation = Schemas["OperationSummaryDto"];

/** The step line: how many steps so far and what the newest one is doing. */
function stepLine(detail: Schemas["OperationDetailDto"] | undefined): string | null {
  const steps = detail?.trace.steps ?? [];
  if (steps.length === 0) return null;
  const current =
    [...steps].reverse().find((step) => step.outcome === "running" || step.outcome === "pending") ??
    steps[steps.length - 1];
  const what = current?.summary || current?.phase;
  return what ? `Step ${steps.length} · ${what}` : `Step ${steps.length}`;
}

type Props = {
  operations: readonly Operation[];
  hosts: readonly Schemas["HostDto"][];
  now: number;
};

/** Hidden when nothing is running. */
export function WorkInProgress({ operations, hosts, now }: Props) {
  const details = useOperationDetails(operations.map((operation) => operation.id));
  if (operations.length === 0) {
    return null;
  }
  const name = hostNamer(hosts);
  const running = operations.filter((operation) => operation.status === "running").length;
  return (
    <section aria-labelledby="wip-title">
      <SectionHeading
        id="wip-title"
        note={running === operations.length ? `${running} running` : `${operations.length} open`}
      >
        Work in progress
      </SectionHeading>
      <RowList label="Work in progress">
        {operations.map((operation) => {
          const line = stepLine(details.get(operation.id));
          return (
            <Row
              key={operation.id}
              kind={operationLook(operation.status)}
              host={operationHost(operation, name)}
              title={operation.goal}
              action={{ label: "Open operation", to: `/operations/${operation.id}` }}
              meta={
                <>
                  {line && <span>{line}</span>}
                  <span>
                    Started{" "}
                    <time dateTime={operation.started_at ?? operation.created_at}>
                      {ago(operation.started_at ?? operation.created_at, now)}
                    </time>
                  </span>
                </>
              }
            />
          );
        })}
      </RowList>
    </section>
  );
}
