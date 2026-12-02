/** Evidence: the triage report, the reads it made, and what it could not see, shown honestly. */
import type { Schemas } from "../../api/client";
import { Link } from "react-router";
import { Icon } from "../../ui/icons";
import { Markdown } from "../../ui/Markdown";
import { Panel, SectionHeading, StatusText } from "../../ui/kit";
import { EmptyState } from "../../ui/states";
import { toolName } from "../operator/tone";
import { triageLook } from "./tone";
import { Time } from "./Time";
import card from "./Card.module.css";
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

/** The model's own steps (planning, finishing), which read nothing on the host. */
const OWN_STEPS = new Set(["propose_plan", "finish", "list_capabilities", "describe_capability"]);

/** The report's evidence, the reads it made and its gaps. */
export function EvidenceSection({ detail }: { detail: Detail }) {
  const { report, triage, tools_used: tools } = detail;
  const outcome = triage ? triageLook(triage.kind) : null;
  const reads = tools.filter((t) => !OWN_STEPS.has(t.name));
  // Suggestions are decided on the investigation that made them.
  const investigation = detail.operations.find((op) => op.kind === "investigate");

  return (
    <section aria-labelledby="evidence-title">
      <SectionHeading id="evidence-title">Evidence</SectionHeading>
      <Panel className={card.card}>
        {outcome && (
          <p className={card.outcome}>
            <StatusText tone={outcome.tone} icon={outcome.icon}>
              {outcome.label}
            </StatusText>
            {triage?.reason && <span className={card.soft}>{triage.reason}</span>}
          </p>
        )}
        <Gaps detail={detail} />
        {report ? (
          <>
            {report.summary && <Markdown text={report.summary} />}
            {report.evidence.length > 0 && (
              <dl className={card.facts}>
                {report.evidence.map((item, i) => (
                  <div key={i} className={card.fact}>
                    <dt>{item.label}</dt>
                    <dd>
                      <b>{item.value}</b>
                      {item.source && (
                        <small>
                          <Icon name="note" size={12} />
                          {item.source}
                        </small>
                      )}
                    </dd>
                  </div>
                ))}
              </dl>
            )}
          </>
        ) : (
          <EmptyState>No investigation report yet.</EmptyState>
        )}
        <div className={card.section}>
          <h3>What it read on the host</h3>
          {reads.length === 0 ? (
            <p className={card.soft}>Nothing read on the host for this incident.</p>
          ) : (
            <ul className={card.reads}>
              {reads.map((tool) => {
                const failed = tool.failures > 0 || tool.refused > 0;
                return (
                  <li
                    key={`${tool.kind}:${tool.name}`}
                    className={card.read}
                    data-failed={failed || undefined}
                  >
                    <Icon name={failed ? "alert" : "ok"} size={13} />
                    {tool.kind === "skill" ? tool.name : toolName(tool.name)}
                    <span>
                      {tool.calls > 1 && `×${tool.calls} · `}
                      {tool.failures > 0 && `${tool.failures} failed · `}
                      {tool.refused > 0 && `${tool.refused} over budget · `}
                      <Time at={tool.last_used} />
                    </span>
                  </li>
                );
              })}
            </ul>
          )}
        </div>
        {report && report.proposals.length > 0 && (
          <div className={card.section}>
            <h3>What it suggested</h3>
            <ul className={card.proposals}>
              {report.proposals.map((proposal, i) => (
                <li key={i}>
                  <code>{proposal.skill}</code>
                  <span>{proposal.reason}</span>
                </li>
              ))}
            </ul>
            <p className={card.approveNote}>
              <Icon name="approval" size={14} />
              <span>
                Nothing runs until you approve it
                {investigation ? (
                  <>
                    {" "}
                    on <Link to={`/operations/${investigation.id}`}>the investigation</Link>.
                  </>
                ) : (
                  "."
                )}
              </span>
            </p>
          </div>
        )}
      </Panel>
    </section>
  );
}
