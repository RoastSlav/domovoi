/** The top of an incident: what it is, where, how bad, what was decided, and the commands. */
import { useState } from "react";
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { HostName, Panel, StatusText, Tag } from "../../ui/kit";
import { ShortId } from "../../ui/ShortId";
import { IncidentActions } from "./IncidentActions";
import { needsAction, severityLook, stateLook, verdictLook } from "./tone";
import { Time } from "./Time";
import styles from "./IncidentPage.module.css";

/** The incident header panel, raised to level 2 while the incident needs action. */
export function IncidentHeader({ detail }: { detail: Schemas["IncidentDetail"] }) {
  const { incident, host } = detail;
  const verdict = verdictLook(incident);
  const severity = severityLook(incident.severity);
  const state = stateLook(incident);
  // What the owner first saw; a different word later is a change worth a small pop.
  const [seen] = useState({ verdict: verdict.label, state: state.label });

  return (
    <Panel
      level={needsAction(incident) ? 2 : 1}
      as="section"
      className={styles.header}
      aria-labelledby="incident-title"
    >
      <Link to="/incidents" className={styles.back}>
        <Icon name="back" />
        Incidents
      </Link>
      <div className={styles.verdictLine}>
        {/* A verdict or state that changes while the page is open pops once into place. */}
        <span key={verdict.label} className={seen.verdict !== verdict.label ? "pop" : undefined}>
          <Tag tone={verdict.tone} icon={verdict.icon}>
            {verdict.label}
          </Tag>
        </span>
        <StatusText tone={severity.tone} icon={severity.icon}>
          {severity.label}
        </StatusText>
        <span key={state.label} className={seen.state !== state.label ? "pop" : undefined}>
          <StatusText tone={state.tone} icon={state.icon}>
            {state.label}
          </StatusText>
        </span>
      </div>
      <h1 id="incident-title" className={styles.title}>
        {incident.title}
      </h1>
      <p className={styles.where}>
        <HostName>{host}</HostName>
        <span>{incident.target ?? "no target"}</span>
        <span className={styles.dot} aria-hidden="true">
          ·
        </span>
        <span className={styles.soft}>{incident.check}</span>
        <span className={styles.dot} aria-hidden="true">
          ·
        </span>
        <ShortId id={incident.id} what="Incident" />
      </p>
      <dl className={styles.times}>
        <div>
          <dt>First seen</dt>
          <dd>
            <Time at={incident.opened_at} />
          </dd>
        </div>
        <div>
          <dt>Last seen</dt>
          <dd>
            <Time at={incident.last_firing_at} />
          </dd>
        </div>
        <div>
          <dt>Fired</dt>
          <dd>{incident.occurrences === 1 ? "once" : `${incident.occurrences} times`}</dd>
        </div>
      </dl>
      <IncidentActions incident={incident} />
    </Panel>
  );
}
