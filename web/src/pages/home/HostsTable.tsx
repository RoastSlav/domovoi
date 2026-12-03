/** Home's host table: presence, what waits on each host, its helper's trust, and the latest fact. */
import { useQueries } from "@tanstack/react-query";
import { Link } from "react-router";
import { api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";
import { Icon } from "../../ui/icons";
import { Panel, SectionHeading, StatusText } from "../../ui/kit";
import { StitchBand, StitchedTile } from "../../ui/Stitch";
import { operationHost, hostNamer } from "../attention/data";
import { ago } from "../attention/format";
import { helperLook } from "../attention/tone";
import { hostState } from "./hostState";
import styles from "./HostsTable.module.css";

type Host = Schemas["HostDto"];

/** Past this many hosts the table shows totals and only the hosts with problems. */
const FULL_LIMIT = 8;

type Props = {
  hosts: readonly Host[];
  operations: readonly Schemas["OperationSummaryDto"][];
  incidents: readonly Schemas["IncidentSummary"][];
  now: number;
};

function useHelpers(hosts: readonly Host[]) {
  // A connected host has a live agent even when the enrolment flag lags behind.
  const withAgent = hosts.filter((host) => host.agent_enrolled || host.connected);
  return useQueries({
    queries: withAgent.map((host) => ({
      queryKey: [...keys.hosts, "helper", host.name],
      queryFn: () =>
        unwrap(api.GET("/api/v1/hosts/{name}/helper", { params: { path: { name: host.name } } })),
    })),
    combine: (results) => {
      const byName = new Map<string, (typeof results)[number]>();
      results.forEach((result, i) => {
        const host = withAgent[i];
        if (host) byName.set(host.name, result);
      });
      return byName;
    },
  });
}

/** The Hosts section. */
export function HostsTable({ hosts, operations, incidents, now }: Props) {
  const name = hostNamer(hosts);
  const approvals = new Map<string, number>();
  for (const op of operations) {
    const host = operationHost(op, name);
    if (op.status === "waiting_approval" && host)
      approvals.set(host, (approvals.get(host) ?? 0) + 1);
  }
  const latest = new Map<string, Schemas["IncidentSummary"]>();
  const critical = new Map<string, number>();
  for (const incident of incidents) {
    const host = name(incident.host_id) ?? "";
    if (!latest.has(host)) latest.set(host, incident);
    if (incident.severity === "critical") critical.set(host, (critical.get(host) ?? 0) + 1);
  }

  const rows = hosts.map((host) => ({
    host,
    state: hostState(
      host,
      { approvals: approvals.get(host.name) ?? 0, critical: critical.get(host.name) ?? 0 },
      now,
    ),
  }));
  const compact = hosts.length > FULL_LIMIT;
  const shown = compact ? rows.filter((row) => row.state.problem) : rows;
  const helpers = useHelpers(shown.map((row) => row.host));
  const online = hosts.filter((host) => host.connected).length;
  const problems = rows.filter((row) => row.state.problem).length;

  return (
    <section aria-labelledby="hosts-title">
      <SectionHeading
        id="hosts-title"
        note={online === hosts.length ? `${online} online` : `${online} of ${hosts.length} online`}
      >
        Hosts
      </SectionHeading>
      {compact && (
        <p className={styles.totals}>
          {problems === 0
            ? "No host has a problem."
            : problems === 1
              ? "Showing the one host with a problem."
              : `Showing the ${problems} hosts with problems.`}
          <Link to="/hosts">All hosts →</Link>
        </p>
      )}
      {shown.length > 0 && (
        <Panel className={styles.panel}>
          <StitchBand className={styles.band} />
          <table className={styles.table}>
            <caption className="visually-hidden">Hosts and what waits on them</caption>
            <thead>
              <tr>
                <th scope="col">
                  <span className="visually-hidden">Machine</span>
                </th>
                <th scope="col">Host</th>
                <th scope="col">Attention</th>
                <th scope="col" className={styles.helperCol}>
                  Helper
                </th>
                <th scope="col" className={styles.latestCol}>
                  Latest
                </th>
              </tr>
            </thead>
            <tbody className="stagger">
              {shown.map(({ host, state }) => {
                const helper = helpers.get(host.name);
                const look = helper?.data ? helperLook(helper.data) : null;
                const incident = latest.get(host.name);
                return (
                  <tr key={host.id}>
                    <td>
                      <StitchedTile
                        tone={state.attention.tone}
                        label={`${host.name}: ${state.attention.label}`}
                      >
                        <Icon name={state.icon} size={20} />
                      </StitchedTile>
                    </td>
                    <th scope="row">
                      <strong>
                        <Link to={`/hosts/${host.name}`} className={styles.hostLink}>
                          {host.name}
                        </Link>
                      </strong>
                      <small>{state.presence}</small>
                    </th>
                    <td>
                      <StatusText tone={state.attention.tone} icon={state.attention.icon}>
                        {state.attention.label}
                      </StatusText>
                      <small className={styles.sub}>{state.attention.sub}</small>
                    </td>
                    <td className={styles.helperCol}>
                      {look ? (
                        <>
                          <StatusText tone={look.tone} icon={look.icon}>
                            {look.label}
                          </StatusText>
                          <small className={styles.sub}>{look.sub}</small>
                        </>
                      ) : helper?.isError ? (
                        <StatusText tone="soft" icon="alert">
                          Could not read
                        </StatusText>
                      ) : helper ? (
                        <small>Reading…</small>
                      ) : (
                        <small>No agent</small>
                      )}
                    </td>
                    <td className={styles.latestCol}>
                      {incident ? (
                        <>
                          <strong>{incident.title}</strong>
                          <small>
                            <time dateTime={incident.last_firing_at}>
                              {ago(incident.last_firing_at, now)}
                            </time>
                          </small>
                        </>
                      ) : host.connected && host.connected_since ? (
                        <>
                          <strong>Quiet</strong>
                          <small>
                            Connected{" "}
                            <time dateTime={host.connected_since}>
                              {ago(host.connected_since, now)}
                            </time>
                          </small>
                        </>
                      ) : (
                        <small>Nothing recent</small>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </Panel>
      )}
    </section>
  );
}
