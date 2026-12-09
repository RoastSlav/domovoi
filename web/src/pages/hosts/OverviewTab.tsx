/**
 * A host at a glance: what is open on it, its readings against their levels, the machine itself
 * and what changed on it. Everything links to where it is decided or explained.
 */
import { useQuery } from "@tanstack/react-query";
import { Link } from "react-router";
import { api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";
import { localizeTimes } from "../../ui/localTimes";
import { Icon } from "../../ui/icons";
import { Panel, SectionHeading, Tag } from "../../ui/kit";
import { StitchedTile } from "../../ui/Stitch";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { Time } from "../incidents/Time";
import { severityLook, verdictLook } from "../incidents/tone";
import { healthGroups, uptimeWords } from "./health";
import { HealthNow } from "./HealthNow";
import { MachineSide } from "./MachineSide";
import { parseProfile, type ParsedProfile } from "./profile";
import { useAdvisories, useChecks, useProfile } from "./queries";
import styles from "./Overview.module.css";

type Detail = Schemas["HostDetailDto"];

function Open({ name, hostId }: { name: string; hostId: string }) {
  const incidents = useQuery({
    queryKey: [...keys.incidents, "host", name],
    queryFn: () =>
      unwrap(api.GET("/api/v1/incidents", { params: { query: { host: name, limit: 5 } } })),
  });
  const advisories = useAdvisories();
  const mine = (advisories.data ?? []).filter((a) => a.host_id === hostId);
  return (
    <section aria-labelledby="recent-title" className={styles.block}>
      <SectionHeading id="recent-title" note="newest first">
        Incidents and notices
      </SectionHeading>
      <Panel className={styles.listPanel}>
        {incidents.isPending ? (
          <Loading label="Loading incidents" delay={300} />
        ) : incidents.isError ? (
          <LoadError error={incidents.error} onRetry={() => void incidents.refetch()} />
        ) : incidents.data.items.length === 0 && mine.length === 0 ? (
          <EmptyState>Nothing recent on this host.</EmptyState>
        ) : (
          <ul className={styles.rows}>
            {incidents.data.items.map((i) => {
              const severity = severityLook(i.severity);
              const verdict = verdictLook(i);
              const open = i.status !== "resolved";
              return (
                <li key={i.id} data-tone={open ? severity.tone : "soft"}>
                  <StitchedTile tone={open ? severity.tone : "soft"} label={severity.label}>
                    <Icon name={severity.icon} size={18} />
                  </StitchedTile>
                  <div className={styles.rowBody}>
                    <Link className={styles.rowTitle} to={`/incidents/${i.id}`}>
                      {i.title}
                    </Link>
                    <span className={styles.rowMeta}>
                      <Tag tone={verdict.tone} icon={verdict.icon} outline>
                        {verdict.label}
                      </Tag>
                      <span>{open ? "Open" : "Resolved"}</span>
                      <span aria-hidden="true">·</span>
                      <Time at={i.last_firing_at} />
                    </span>
                  </div>
                </li>
              );
            })}
            {mine.map((a) => (
              <li key={a.id} data-tone="blue">
                <StitchedTile tone="blue" label="Notice">
                  <Icon name="info" size={18} />
                </StitchedTile>
                <div className={styles.rowBody}>
                  <b className={styles.rowTitle}>{a.title}</b>
                  <span className={styles.rowMeta}>{localizeTimes(a.detail)}</span>
                </div>
              </li>
            ))}
          </ul>
        )}
      </Panel>
    </section>
  );
}

/**
 * Readings a check stopped sending, each with when it stopped and its last value. Said plainly,
 * because a reading that goes quiet can be a disk or container that is gone.
 */
function Retired({ facts }: { facts: Detail["retired_facts"] }) {
  return (
    <Panel as="section" className={styles.retired} aria-labelledby="retired-title">
      <h3 id="retired-title">No longer reported</h3>
      <p className={styles.soft}>
        The agent&apos;s check stopped sending these. That happens when what it measured is gone,
        such as a removed disk or a deleted container. A new reading brings one back.
      </p>
      <ul>
        {facts.map((r) => (
          <li key={r.fact.key}>
            <span>{r.fact.label}</span>{" "}
            <span className={styles.soft}>
              last {r.fact.value}
              {r.fact.unit ? ` ${r.fact.unit}` : ""}, stopped <Time at={r.retired_at} />
            </span>
          </li>
        ))}
      </ul>
    </Panel>
  );
}

/** The Overview tab. */
export function OverviewTab({ detail }: { detail: Detail }) {
  const name = detail.host.name;
  const profile = useProfile(name);
  const checks = useChecks(name);
  const parsed: ParsedProfile | null = profile.data ? parseProfile(profile.data) : null;
  const empty = { uptime: null, load: null, memory: null, swap: null, disks: [] };
  const groups = healthGroups(detail.facts, parsed?.vitals ?? empty, checks.data?.checks ?? []);
  return (
    <div className={styles.overview}>
      <div className={styles.main}>
        <Open name={name} hostId={detail.host.id} />
        {profile.isPending ? (
          <Loading label="Reading the host" delay={300} />
        ) : (
          <HealthNow groups={groups} />
        )}
        {detail.retired_facts.length > 0 && <Retired facts={detail.retired_facts} />}
      </div>
      <MachineSide
        parsed={parsed}
        collectedAt={profile.data?.collected_at ?? null}
        upFor={uptimeWords(detail.facts)}
      />
    </div>
  );
}
