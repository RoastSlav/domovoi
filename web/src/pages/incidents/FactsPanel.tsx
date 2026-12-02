/** The right column: the incident's facts at a glance, and similar past fixes. */
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { HostName, Panel, SectionHeading, StatusText, Tag } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { useSimilar } from "./queries";
import { severityLook, stateLook, verdictLook } from "./tone";
import { absolute, Time } from "./Time";
import styles from "./Sections.module.css";

function When({ at }: { at: string }) {
  return (
    <>
      <Time at={at} />
      <small>{absolute(at)}</small>
    </>
  );
}

/** Host, check, target, severity, verdict, state, times and the known condition. */
export function Facts({ detail }: { detail: Schemas["IncidentDetail"] }) {
  const { incident, host, known_condition: rule } = detail;
  const verdict = verdictLook(incident);
  const severity = severityLook(incident.severity);
  const state = stateLook(incident);
  const rows: Array<[string, React.ReactNode]> = [
    ["Host", <HostName key="h">{host}</HostName>],
    ["Check", <code key="c">{incident.check}</code>],
    ["Target", incident.target ?? "None"],
    [
      "Verdict",
      <Tag key="v" tone={verdict.tone} icon={verdict.icon}>
        {verdict.label}
      </Tag>,
    ],
    [
      "Severity",
      <StatusText key="s" tone={severity.tone} icon={severity.icon}>
        {severity.label}
      </StatusText>,
    ],
    [
      "State",
      <StatusText key="t" tone={state.tone} icon={state.icon}>
        {state.label}
      </StatusText>,
    ],
    ["First seen", <When key="o" at={incident.opened_at} />],
    ["Last seen", <When key="l" at={incident.last_firing_at} />],
    ["Fired", incident.occurrences === 1 ? "Once" : `${incident.occurrences} times`],
  ];
  if (incident.resolved_at) {
    rows.push(["Resolved", <When key="r" at={incident.resolved_at} />]);
  }
  rows.push(["Known condition", rule ? <code key="k">{rule}</code> : "None applies"]);

  return (
    <section aria-labelledby="facts-title">
      <SectionHeading id="facts-title">Facts</SectionHeading>
      <Panel className={styles.card}>
        <dl className={styles.facts}>
          {rows.map(([label, value]) => (
            <div key={label}>
              <dt>{label}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
        {rule && (
          <p className={styles.soft}>
            A known condition marks this finding on this host and target as expected. A critical
            finding is never silenced by it.
          </p>
        )}
      </Panel>
    </section>
  );
}

/** Past operations that fixed something like this, best first, and whether the fix held. */
export function SimilarFixes({ id }: { id: string }) {
  const similar = useSimilar(id);
  return (
    <section aria-labelledby="similar-title">
      <SectionHeading
        id="similar-title"
        note={
          similar.data && similar.data.items.length > 5
            ? `5 of ${similar.data.items.length}, best matches first`
            : undefined
        }
      >
        Similar past fixes
      </SectionHeading>
      <Panel className={styles.card}>
        {similar.isPending ? (
          <Loading label="Looking for similar fixes" />
        ) : similar.isError ? (
          <LoadError error={similar.error} onRetry={() => void similar.refetch()} />
        ) : similar.data.items.length === 0 ? (
          <EmptyState>Nothing like this has been fixed on this host before.</EmptyState>
        ) : (
          <ul className={`${styles.similar} stagger`}>
            {similar.data.items.slice(0, 5).map(({ operation }) => (
              <li key={operation.operation_id}>
                <Link to={`/operations/${operation.operation_id}`}>{operation.goal}</Link>
                <span className={styles.similarMeta}>
                  {operation.verified ? (
                    <Tag tone="sage" icon="verified" outline>
                      Fix verified
                    </Tag>
                  ) : (
                    <Tag tone="soft" icon="info" outline>
                      Not verified
                    </Tag>
                  )}
                  <Time at={operation.ended_at} />
                </span>
              </li>
            ))}
          </ul>
        )}
      </Panel>
    </section>
  );
}
