/** The host rows: machine, name and presence, what waits on it, helper trust and the agent. */
import { useQueries } from "@tanstack/react-query";
import { Link } from "react-router";
import { api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";
import { Icon } from "../../ui/icons";
import { Panel, StatusText } from "../../ui/kit";
import { StitchedTile } from "../../ui/Stitch";
import { useNow } from "../attention/useNow";
import { helperLook, hostIcon, hostState, linkLook, presence } from "./tone";
import styles from "../../ui/listPage.module.css";
import own from "./HostsPage.module.css";

type Host = Schemas["HostDto"];

/** Each listed host's helper trust, read once per host that has an agent. */
function useHelpers(hosts: readonly Host[]) {
  const withAgent = hosts.filter((h) => h.agent_enrolled || h.connected);
  return useQueries({
    queries: withAgent.map((h) => ({
      queryKey: [...keys.hosts, "helper", h.name],
      queryFn: () =>
        unwrap(api.GET("/api/v1/hosts/{name}/helper", { params: { path: { name: h.name } } })),
    })),
    combine: (results) => new Map(results.map((r, i) => [withAgent[i]!.name, r])),
  });
}

function HostRow({
  host,
  helper,
  now,
}: {
  host: Host;
  helper: ReturnType<typeof useHelpers> extends Map<string, infer R> ? R | undefined : never;
  now: number;
}) {
  const state = hostState(host, { approvals: 0, critical: 0 }, now);
  const link = linkLook(host);
  const trust = helper?.data ? helperLook(helper.data) : null;
  return (
    <tr
      className={`${styles.row} ${state.problem ? styles.need : ""}`}
      data-tone={state.attention.tone}
    >
      <td className={own.tileCell}>
        <StitchedTile tone={state.attention.tone} label={`${host.name}: ${state.attention.label}`}>
          <Icon name={hostIcon(host)} size={20} />
        </StitchedTile>
      </td>
      <td className={styles.what}>
        <Link to={`/hosts/${host.name}`} className={styles.title}>
          {host.name}
        </Link>
        <span className={styles.where}>{presence(host, now)}</span>
      </td>
      <td>
        <StatusText tone={state.attention.tone} icon={state.attention.icon}>
          {state.attention.label}
        </StatusText>
        <span className={styles.waitLine}>{state.attention.sub}</span>
      </td>
      <td>
        {trust ? (
          <>
            <StatusText tone={trust.tone} icon={trust.icon}>
              {trust.label}
            </StatusText>
            <span className={styles.waitLine}>{trust.sub}</span>
          </>
        ) : (
          <span className={own.soft}>
            {helper?.isError ? "Could not read" : helper ? "Reading…" : "No agent"}
          </span>
        )}
      </td>
      <td>
        <StatusText tone={link.tone} icon={link.icon}>
          {link.label}
        </StatusText>
        <span className={styles.waitLine}>
          {host.version
            ? `Agent ${host.version}`
            : host.reported_release
              ? `Agent ${host.reported_release}`
              : "–"}
        </span>
      </td>
    </tr>
  );
}

/** The hosts in a panel table. */
export function HostTable({ hosts }: { hosts: Host[] }) {
  const helpers = useHelpers(hosts);
  const now = useNow();
  return (
    <Panel className={styles.tableWrap}>
      <table className={styles.table}>
        <thead>
          <tr>
            <th scope="col">
              <span className="visually-hidden">Machine</span>
            </th>
            <th scope="col">Host</th>
            <th scope="col">Attention</th>
            <th scope="col">Helper</th>
            <th scope="col">Agent</th>
          </tr>
        </thead>
        <tbody className="stagger">
          {hosts.map((host) => (
            <HostRow key={host.id} host={host} helper={helpers.get(host.name)} now={now} />
          ))}
        </tbody>
      </table>
    </Panel>
  );
}
