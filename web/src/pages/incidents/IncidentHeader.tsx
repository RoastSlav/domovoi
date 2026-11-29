/** The top of an incident: what it is, where, how bad, what was decided, and the commands. */
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { HostName, Panel, StatusText, Tag } from "../../ui/kit";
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
        <Tag tone={verdict.tone} icon={verdict.icon}>
          {verdict.label}
        </Tag>
        <StatusText tone={severity.tone} icon={severity.icon}>
          {severity.label}
        </StatusText>
        <StatusText tone={state.tone} icon={state.icon}>
          {state.label}
        </StatusText>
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
