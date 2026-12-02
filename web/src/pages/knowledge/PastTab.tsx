/**
 * The Past work tab: finished operations, newest first or best match for the words, each with
 * what it found (problem, cause, fix) so a past fix can be found by its symptoms. They can be
 * narrowed to how the work ended and put in another order; both act on the 50 the hub returns
 * (the newest, or the best matches). A row opens the operation, where its story is confirmed or
 * corrected. History is evidence, never permission.
 */
import { useState } from "react";
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Select, type Option } from "../../ui/fields";
import { Icon } from "../../ui/icons";
import { Panel, SectionHeading, Tag } from "../../ui/kit";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { Time } from "../incidents/Time";
import { operationLook, sentenceCase } from "../operations/tone";
import { usePastWork } from "./queries";
import list from "../../ui/listPage.module.css";
import styles from "./Knowledge.module.css";

type Past = Schemas["PastOperationDto"];

/** How finished work can end, in the order the filter offers them. */
const ENDINGS = ["succeeded", "failed", "escalated", "cancelled"] as const;

type Order = "relevance" | "newest" | "oldest";

const ENDED: Option<string>[] = [
  { value: "", label: "Any way", icon: "operations" },
  ...ENDINGS.map((e) => {
    const look = operationLook(e);
    return { value: e, label: look.label, icon: look.icon };
  }),
];

/** The rows to show: those that ended as `ended` (or all), in `order`. */
export function arrangePast<T extends { operation: { outcome: string; ended_at: string } }>(
  items: readonly T[],
  ended: string,
  order: Order,
): T[] {
  const kept = items.filter((i) => !ended || i.operation.outcome === ended);
  if (order === "relevance") return kept;
  const at = (i: T) => Date.parse(i.operation.ended_at);
  return [...kept].sort((a, b) => (order === "newest" ? at(b) - at(a) : at(a) - at(b)));
}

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
  const searching = Boolean(q.trim());
  const [ended, setEnded] = useState("");
  const [picked, setPicked] = useState<Order | null>(null);
  const order: Order = picked ?? (searching ? "relevance" : "newest");
  const orders: Option<Order>[] = [
    ...(searching ? [{ value: "relevance" as const, label: "Best match" }] : []),
    { value: "newest", label: "Newest first" },
    { value: "oldest", label: "Oldest first" },
  ];
  const items = past.data ? arrangePast(past.data.items, ended, order) : [];

  return (
    <section className={styles.section} aria-labelledby="past-title">
      <div className={styles.sectionBar}>
        <SectionHeading id="past-title" note="evidence, never permission">
          Past work
        </SectionHeading>
        <div className={list.filters}>
          <Select label="Ended" value={ended} onChange={setEnded} options={ENDED} />
          <Select
            label="Order"
            value={orders.some((o) => o.value === order) ? order : "newest"}
            onChange={setPicked}
            options={orders}
          />
        </div>
      </div>
      {past.isPending ? (
        <Loading label="Reading past work" delay={300} />
      ) : past.isError ? (
        <LoadError error={past.error} onRetry={() => void past.refetch()} />
      ) : past.data.items.length > 0 && items.length === 0 ? (
        <Panel>
          <EmptyPanel title={`None ${operationLook(ended).label.toLowerCase()}`}>
            None of the {past.data.items.length} shown ended this way.{" "}
            <button type="button" className={styles.inlineLink} onClick={() => setEnded("")}>
              Show every ending
            </button>
          </EmptyPanel>
        </Panel>
      ) : past.data.items.length === 0 ? (
        <Panel>
          <EmptyPanel title={q ? "Nothing matches" : "No finished work yet"}>
            {q
              ? "Try the words of a symptom, a check or a service."
              : "When an operation finishes, what it found and did shows up here."}
          </EmptyPanel>
        </Panel>
      ) : (
        <Panel
          as="ul"
          key={`${ended}-${order}`}
          className={`${styles.groups} ${styles.lines} ${styles.noteList} stagger`}
        >
          {items.map(({ operation: op, snippet }) => {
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
