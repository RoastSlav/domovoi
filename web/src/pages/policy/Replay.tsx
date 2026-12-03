/**
 * What a replay found: rules re-run over decisions the hub recorded, said as counts (same,
 * changed and how, could not re-run) and, when asked, the decisions that would change, each
 * as before and after. Used by the publish flow and the Shadow tab.
 */
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Tag } from "../../ui/kit";
import { Time } from "../incidents/Time";
import { outcomeOf } from "./decision";
import { outcomeLook } from "./tone";
import type { Names } from "./words";
import styles from "./Policy.module.css";

type Summary = Schemas["SimulationSummaryDto"] & {
  same?: number;
  not_replayable?: number;
  newly_requires_approval?: number;
};

/** The counts, in one or two sentences. */
export function ReplaySummary({ summary }: { summary: Summary }) {
  if (summary.evaluated === 0)
    return (
      <p className={styles.soft}>
        Nothing recorded can be re-run against these rules yet, so there is nothing to compare. The
        hub keeps what it needs while its shadow recorder is on.
      </p>
    );
  if ((summary.not_replayable ?? 0) >= summary.evaluated)
    return (
      <p className={styles.soft}>
        None of the last {summary.evaluated} recorded decisions could be re-run: what they were
        decided on was not kept, so there is nothing to compare yet.
      </p>
    );
  const parts = [
    summary.newly_allowed > 0 && `${summary.newly_allowed} would now run on their own`,
    (summary.newly_requires_approval ?? 0) > 0 &&
      `${summary.newly_requires_approval} would now ask you`,
    summary.newly_denied > 0 && `${summary.newly_denied} would now never run`,
  ].filter(Boolean);
  return (
    <div className={styles.replayCounts}>
      <p>
        Of the last <b>{summary.evaluated}</b> recorded decisions,{" "}
        <b>{summary.same ?? summary.evaluated - summary.changed}</b> stay the same
        {summary.changed > 0 ? (
          <>
            {" "}
            and <b>{summary.changed}</b> change: {parts.join(", ")}.
          </>
        ) : (
          "."
        )}
      </p>
      {(summary.not_replayable ?? 0) > 0 && (
        <p className={styles.soft}>
          {summary.not_replayable} could not be re-run: what they were decided on was not kept.
        </p>
      )}
    </div>
  );
}

/** The decisions a replay changed: what, where, when, before and after. */
export function ReplayItems({
  items,
  names,
}: {
  items: Schemas["SimulationItemDto"][];
  names: Names;
}) {
  const changed = items.filter(
    (i) => i.enforced?.comparison === "changed" || i.shadow?.comparison === "changed",
  );
  if (changed.length === 0) return <p className={styles.soft}>No decision changes.</p>;
  return (
    <ul className={styles.lines} aria-label="Decisions that change">
      {changed.map((item) => {
        const run = item.enforced?.comparison === "changed" ? item.enforced : item.shadow;
        const was = outcomeOf(run?.baseline);
        const now = outcomeOf(run?.simulated);
        return (
          <li key={item.execution_id} className={styles.line} data-tone="ochre">
            <div className={styles.sentence}>
              <p>
                <b>{names.contracts.get(item.contract) ?? item.contract}</b> on{" "}
                {names.hosts.get(item.host_id) ?? "a removed host"}
              </p>
              <small className={styles.meta}>
                <Time at={item.evaluated_at} exact /> ·{" "}
                <Link className={styles.inlineLink} to={`/operations/${item.operation_id}`}>
                  its operation
                </Link>
              </small>
            </div>
            <div className={styles.tags}>
              <Outcome value={was} />
              <Icon name="chevron" size={14} />
              <Outcome value={now} />
            </div>
          </li>
        );
      })}
    </ul>
  );
}

function Outcome({ value }: { value: string | null }) {
  if (!value)
    return (
      <Tag tone="soft" icon="question" outline>
        Unknown
      </Tag>
    );
  const look = outcomeLook(value);
  return (
    <Tag tone={look.tone} icon={look.icon}>
      {look.label}
    </Tag>
  );
}
