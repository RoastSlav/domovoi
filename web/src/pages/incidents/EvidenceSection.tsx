/** Evidence: the triage report, the reads it made, and what it could not see, shown honestly. */
import type { ReactNode } from "react";
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Icon, type IconName } from "../../ui/icons";
import { Markdown } from "../../ui/Markdown";
import { Panel, SectionHeading, StatusText } from "../../ui/kit";
import { EmptyState } from "../../ui/states";
import { toolName } from "../operator/tone";
import { triageLook } from "./tone";
import { Time } from "./Time";
import ev from "./Evidence.module.css";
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

/** A part of the evidence card: an icon, a title and a count over its rows. */
function Part({
  icon,
  title,
  count,
  children,
}: {
  icon: IconName;
  title: string;
  count?: number;
  children: ReactNode;
}) {
  return (
    <div className={ev.part}>
      <h3 className={ev.partTitle}>
        <Icon name={icon} size={14} />
        {title}
        {count !== undefined && <span>{count}</span>}
      </h3>
      {children}
    </div>
  );
}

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
      <Panel className={ev.panel}>
        <div className={ev.part}>
          {outcome && (
            <p className={ev.outcome}>
              <StatusText tone={outcome.tone} icon={outcome.icon}>
                {outcome.label}
              </StatusText>
              {triage?.reason && <span>{triage.reason}</span>}
            </p>
          )}
          <Gaps detail={detail} />
          {report ? (
            <>
              {report.summary && (
                <div className={ev.summary}>
                  <Markdown text={report.summary} />
                </div>
              )}
              {report.evidence.length > 0 && (
                <dl className={ev.facts}>
                  {report.evidence.map((item, i) => (
                    <div key={i}>
                      <dt>{item.label}</dt>
                      <dd>
                        <b>{item.value}</b>
                        {item.source && <small>from {item.source}</small>}
                      </dd>
                    </div>
                  ))}
                </dl>
              )}
            </>
          ) : (
            <EmptyState>No investigation report yet.</EmptyState>
          )}
        </div>
        <Part icon="search" title="Read on the host" count={reads.length}>
          {reads.length === 0 ? (
            <p className={ev.soft}>Nothing was read on the host for this incident.</p>
          ) : (
            <ul className={ev.rows}>
              {reads.map((tool) => {
                const failed = tool.failures > 0 || tool.refused > 0;
                return (
                  <li key={`${tool.kind}:${tool.name}`} data-failed={failed || undefined}>
                    <Icon name={failed ? "alert" : "ok"} size={14} />
                    <span className={ev.rowName}>
                      {tool.kind === "skill" ? tool.name : toolName(tool.name)}
                    </span>
                    <span className={ev.rowMeta}>
                      {tool.calls === 1 ? "once" : `${tool.calls} times`}
                      {tool.failures > 0 && `, ${tool.failures} failed`}
                      {tool.refused > 0 && `, ${tool.refused} over budget`}
                      {" · "}
                      <Time at={tool.last_used} />
                    </span>
                  </li>
                );
              })}
            </ul>
          )}
        </Part>
        {report && report.proposals.length > 0 && (
          <Part icon="plan" title="Suggested" count={report.proposals.length}>
            <ul className={ev.rows}>
              {report.proposals.map((proposal, i) => (
                <li key={i} className={ev.suggestion}>
                  <code>{proposal.skill}</code>
                  <span>{proposal.reason}</span>
                </li>
              ))}
            </ul>
            <p className={ev.approve}>
              <Icon name="approval" size={14} />
              <span>Nothing runs until you approve it.</span>
              {investigation && (
                <Link to={`/operations/${investigation.id}`}>
                  Review on the investigation
                  <Icon name="chevron" size={14} />
                </Link>
              )}
            </p>
          </Part>
        )}
      </Panel>
    </section>
  );
}
