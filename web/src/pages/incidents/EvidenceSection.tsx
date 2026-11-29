/** Evidence: the triage report, the reads it made, and what it could not see, shown honestly. */
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Panel, SectionHeading, StatusText } from "../../ui/kit";
import { EmptyState } from "../../ui/states";
import { triageLook } from "./tone";
import { Time } from "./Time";
import styles from "./Sections.module.css";

type Detail = Schemas["IncidentDetail"];

function Gaps({ detail }: { detail: Detail }) {
  const { blind, uncovered, report } = detail;
  const problems = report?.field_problems ?? [];
  if (!blind && !uncovered && problems.length === 0) {
    return null;
  }
  return (
    <div className={styles.gaps} role="note" aria-label="What it could not see">
      {blind && (
        <p>
          <Icon name="alert" />
          <span>
            <strong>The check cannot read what it watches.</strong> {blind.why} <em>Fix:</em>{" "}
            {blind.fix}
          </span>
        </p>
      )}
      {uncovered && (
        <p>
          <Icon name="alert" />
          <span>
            <strong>
              {uncovered.events === 1 ? "1 security event" : `${uncovered.events} security events`}{" "}
              arrived after the report
            </strong>
            , the latest <Time at={uncovered.latest} />. The verdict does not cover them.
          </span>
        </p>
      )}
      {problems.map((problem, i) => (
        <p key={i}>
          <Icon name="info" />
          <span>{problem}</span>
        </p>
      ))}
    </div>
  );
}

/** The report's evidence, the tools it used and its gaps. */
export function EvidenceSection({ detail }: { detail: Detail }) {
  const { report, triage, tools_used: tools } = detail;
  const outcome = triage ? triageLook(triage.kind) : null;

  return (
    <section aria-labelledby="evidence-title">
      <SectionHeading id="evidence-title">Evidence</SectionHeading>
      <Panel className={styles.card}>
        {outcome && (
          <p className={styles.triage}>
            <StatusText tone={outcome.tone} icon={outcome.icon}>
              {outcome.label}
            </StatusText>
            {triage?.reason && <span className={styles.soft}>{triage.reason}</span>}
          </p>
        )}
        <Gaps detail={detail} />
        {report ? (
          <>
            <p>{report.summary}</p>
            {report.evidence.length > 0 && (
              <dl className={styles.evidence}>
                {report.evidence.map((item, i) => (
                  <div key={i}>
                    <dt>{item.label}</dt>
                    <dd>
                      {item.value}
                      <small>{item.source}</small>
                    </dd>
                  </div>
                ))}
              </dl>
            )}
          </>
        ) : (
          <EmptyState>No investigation report yet.</EmptyState>
        )}
        <div className={styles.block}>
          <h3>Reads it made</h3>
          {tools.length === 0 ? (
            <p className={styles.soft}>No reads recorded for this incident.</p>
          ) : (
            <ul className={styles.tools}>
              {tools.map((tool) => (
                <li key={`${tool.kind}:${tool.name}`}>
                  <code>{tool.name}</code>
                  <span className={styles.soft}>
                    {tool.kind === "skill" ? "skill" : "read"}, {tool.calls}{" "}
                    {tool.calls === 1 ? "call" : "calls"}
                    {tool.failures > 0 && `, ${tool.failures} failed`}
                    {tool.refused > 0 && `, ${tool.refused} refused`}
                  </span>
                  <span className={styles.soft}>
                    <Time at={tool.last_used} />
                  </span>
                </li>
              ))}
            </ul>
          )}
        </div>
        {report && report.proposals.length > 0 && (
          <div className={styles.block}>
            <h3>What it suggested</h3>
            <ul className={styles.tools}>
              {report.proposals.map((proposal, i) => (
                <li key={i}>
                  <code>{proposal.skill}</code>
                  <span>{proposal.reason}</span>
                </li>
              ))}
            </ul>
            <p className={styles.soft}>
              Suggestions run only after you approve them on the operation.
            </p>
          </div>
        )}
      </Panel>
    </section>
  );
}
