/**
 * The Past work tab: finished operations, newest first or best match for the words, each with
 * what it found (problem, cause, fix) so a past fix can be found by its symptoms. A row opens
 * the operation, where its story is confirmed or corrected. History is evidence, never
 * permission.
 */
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Panel, SectionHeading, Tag } from "../../ui/kit";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { Time } from "../incidents/Time";
import { operationLook, sentenceCase } from "../operations/tone";
import { usePastWork } from "./queries";
import styles from "./Knowledge.module.css";

type Past = Schemas["PastOperationDto"];

const FIELDS = [
  { field: "problem", label: "Problem" },
  { field: "cause", label: "Cause" },
  { field: "fix", label: "Fix" },
] as const;

function Story({ op }: { op: Past }) {
  const said = FIELDS.map((f) => ({
    ...f,
    entry: op.narrative.find((n) => n.field === f.field),
  })).filter((f) => f.entry?.value);
  if (said.length === 0) return null;
  return (
    <dl className={styles.story}>
      {said.map(({ field, label, entry }) => (
        <div key={field}>
          <dt>{label}</dt>
          <dd>{String(entry?.value ?? "")}</dd>
        </div>
      ))}
    </dl>
  );
}

/** The tab. `host` narrows to that host's operations. */
export function PastTab({ host, q }: { host: Schemas["HostDto"] | null; q: string }) {
  const past = usePastWork(q.trim(), host?.name ?? "");

  return (
    <section className={styles.section} aria-labelledby="past-title">
      <SectionHeading
        id="past-title"
        note={q.trim() ? "best match first" : "newest first; evidence, never permission"}
      >
        Past work
      </SectionHeading>
      {past.isPending ? (
        <Loading label="Reading past work" delay={300} />
      ) : past.isError ? (
        <LoadError error={past.error} onRetry={() => void past.refetch()} />
      ) : past.data.items.length === 0 ? (
        <Panel>
          <EmptyPanel title={q ? "Nothing matches" : "No finished work yet"}>
            {q
              ? "Try the words of a symptom, a check or a service."
              : "When an operation finishes, what it found and did shows up here."}
          </EmptyPanel>
        </Panel>
      ) : (
        <Panel as="ul" className={`${styles.groups} ${styles.lines} ${styles.noteList} stagger`}>
          {past.data.items.map(({ operation: op, snippet }) => {
            const look = operationLook(op.outcome);
            const hosts = op.hosts.map((h) => h.name ?? "a removed host").join(", ");
            return (
              <li
                key={op.operation_id}
                className={`${styles.line} ${styles.noteRow} ${styles.pastRow}`}
                data-tone={look.tone}
              >
                <span className={styles.what}>
                  <Link className={styles.rowLink} to={`/operations/${op.operation_id}`}>
                    {sentenceCase(op.goal)}
                  </Link>
                  <small>
                    {hosts || "no host"} · ended <Time at={op.ended_at} />
                    {op.verified ? " · checked afterwards" : ""}
                  </small>
                  {snippet && !op.narrative.length && (
                    <small className={styles.snippet}>{snippet}</small>
                  )}
                  <Story op={op} />
                </span>
                <span className={styles.tags}>
                  <Tag tone={look.tone} icon={look.icon}>
                    {look.label}
                  </Tag>
                </span>
                <Icon name="chevron" className={styles.chevron} />
              </li>
            );
          })}
        </Panel>
      )}
    </section>
  );
}
