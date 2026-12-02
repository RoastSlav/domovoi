/** The incident rows: verdict first, then severity, what and where, state, firings and last seen. */
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { HostName, Panel, StatusText, Tag } from "../../ui/kit";
import { needsAction, severityLook, stateLook, verdictLook } from "./tone";
import { Time } from "./Time";
import styles from "./IncidentsPage.module.css";

type Incident = Schemas["IncidentSummary"];

/** One incident as a table row; the title link covers the row so a click or Enter opens it. */
function IncidentRow({ incident, hostName }: { incident: Incident; hostName: string }) {
  const verdict = verdictLook(incident);
  const severity = severityLook(incident.severity);
  const state = stateLook(incident);
  return (
    <tr
      className={`${styles.row} ${needsAction(incident) ? styles.need : ""}`}
      data-tone={needsAction(incident) ? "red" : verdict.tone}
    >
      <td>
        <Tag tone={verdict.tone} icon={verdict.icon}>
          {verdict.label}
        </Tag>
        <span className={styles.severity}>
          <StatusText tone={severity.tone} icon={severity.icon}>
            {severity.label}
          </StatusText>
        </span>
      </td>
      <td className={styles.what}>
        <Link to={`/incidents/${incident.id}`} className={styles.title}>
          {incident.title}
        </Link>
        <span className={styles.where}>
          <HostName>{hostName}</HostName>
          {incident.target ?? incident.check}
          {incident.first_scan && <span className={styles.firstScan}>First scan</span>}
        </span>
      </td>
      <td>
        <StatusText tone={state.tone} icon={state.icon}>
          {state.label}
        </StatusText>
      </td>
      <td className={styles.num}>
        {incident.occurrences}
        <span className="visually-hidden"> times</span>
      </td>
      <td className={styles.seen}>
        <Time at={incident.last_firing_at} />
      </td>
    </tr>
  );
}

/** The incidents of one tab in a panel table. */
export function IncidentTable({
  items,
  hostNames,
}: {
  items: Incident[];
  hostNames: Map<string, string>;
}) {
  return (
    <Panel className={styles.tableWrap}>
      <table className={styles.table}>
        <thead>
          <tr>
            <th scope="col">Verdict</th>
            <th scope="col">Incident</th>
            <th scope="col">State</th>
            <th scope="col" className={styles.num}>
              Fired
            </th>
            <th scope="col">Last seen</th>
          </tr>
        </thead>
        <tbody className="stagger">
          {items.map((incident) => (
            <IncidentRow
              key={incident.id}
              incident={incident}
              hostName={hostNames.get(incident.host_id) ?? "Unknown host"}
            />
          ))}
        </tbody>
      </table>
    </Panel>
  );
}
