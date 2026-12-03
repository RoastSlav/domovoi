/**
 * One recorded decision opened: what the rules in force decided and what the trial rules would
 * have, each with the rules that won, why, and the hard limits that applied; then what was
 * missing when it was judged.
 */
import { Link } from "react-router";
import { Tag } from "../../ui/kit";
import { LoadError, Loading } from "../../ui/states";
import { errorWords, limitWords, readDecision, reasonWords } from "./decision";
import { useShadowDetail } from "./queries";
import { outcomeLook } from "./tone";
import styles from "./Policy.module.css";

/** The opened row. */
export function ShadowDetail({ executionId }: { executionId: string }) {
  const detail = useShadowDetail(executionId);
  if (detail.isError)
    return <LoadError error={detail.error} onRetry={() => void detail.refetch()} />;
  if (!detail.data) return <Loading label="Loading the decision" delay={300} />;
  const d = detail.data;
  return (
    <div className={styles.versionBody}>
      <div className={styles.decisions}>
        <Decision title="Rules in force" value={d.enforced} />
        <Decision title="Trial rules" value={d.shadow} />
      </div>
      {d.gaps.length > 0 && (
        <p className={styles.soft}>
          Missing when judged:{" "}
          {d.gaps
            .map((g) => {
              const v = g as Record<string, unknown>;
              return String(v.input ?? v.kind ?? v.what ?? JSON.stringify(g));
            })
            .join(", ")}
          .
        </p>
      )}
      <Link className={styles.inlineLink} to={`/operations/${d.operation_id}`}>
        Open its operation
      </Link>
    </div>
  );
}

function Decision({ title, value }: { title: string; value: unknown }) {
  const d = readDecision(value);
  return (
    <section className={styles.decision} aria-label={title}>
      <p className={styles.subhead}>{title}</p>
      {!d ? (
        <p className={styles.soft}>Not judged.</p>
      ) : "error" in d ? (
        <p className={styles.soft}>Could not decide: {errorWords(d.error)}.</p>
      ) : (
        <>
          <DecisionTag outcome={d.outcome} />
          <p>
            {reasonWords(d.reason)}
            {d.winners.length > 0 && (
              <>
                {" "}
                (<span className={styles.mono}>{d.winners.join(", ")}</span>)
              </>
            )}
            .
          </p>
          {d.limits.length > 0 && (
            <p className={styles.soft}>Held back because {d.limits.map(limitWords).join("; ")}.</p>
          )}
        </>
      )}
    </section>
  );
}

function DecisionTag({ outcome }: { outcome: string }) {
  const look = outcomeLook(outcome);
  return (
    <Tag tone={look.tone} icon={look.icon}>
      {look.label}
    </Tag>
  );
}
