/** A host at a glance: what it is, what it reports, what it stopped reporting, and its notices. */
import { useQuery } from "@tanstack/react-query";
import { Link } from "react-router";
import { api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";
import { Panel, SectionHeading, StatusText } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { Time } from "../incidents/Time";
import { severityLook } from "../incidents/tone";
import { useAdvisories, useProfile } from "./queries";
import styles from "./HostPage.module.css";

type Detail = Schemas["HostDetailDto"];

function Facts({ detail }: { detail: Detail }) {
  return (
    <section aria-labelledby="facts-title">
      <SectionHeading id="facts-title" note="latest values, last 24 h">
        What it reports
      </SectionHeading>
      <Panel className={styles.card}>
        {detail.facts.length === 0 ? (
          <EmptyState>Nothing reported yet. Agents send their facts every hour.</EmptyState>
        ) : (
          <dl className={styles.factGrid}>
            {detail.facts.map((f) => (
              <div key={f.key}>
                <dt>{f.label}</dt>
                <dd>
                  {f.value}
                  {f.unit ? ` ${f.unit}` : ""}
                  <small>
                    <Time at={f.observed_at} />
                  </small>
                </dd>
              </div>
            ))}
          </dl>
        )}
        {detail.retired_facts.length > 0 && (
          <p className={styles.soft}>
            No longer reported: {detail.retired_facts.map((r) => r.fact.label).join(", ")}
          </p>
        )}
      </Panel>
    </section>
  );
}

function Profile({ name }: { name: string }) {
  const profile = useProfile(name);
  if (profile.isPending) return <Loading label="Reading the profile" delay={300} />;
  if (profile.isError) return null;
  return (
    <section aria-labelledby="profile-title">
      <SectionHeading id="profile-title" note={<Time at={profile.data.collected_at} />}>
        What the hub learned about it
      </SectionHeading>
      <Panel className={styles.card}>
        <ul className={styles.checklist}>
          {profile.data.sections.map((s) => (
            <li key={s.title}>
              <StatusText tone={s.ok ? "sage" : "ochre"} icon={s.ok ? "ok" : "alert"}>
                {s.title}
              </StatusText>
            </li>
          ))}
        </ul>
      </Panel>
    </section>
  );
}

function Recent({ name, hostId }: { name: string; hostId: string }) {
  const incidents = useQuery({
    queryKey: [...keys.incidents, "host", name],
    queryFn: () =>
      unwrap(api.GET("/api/v1/incidents", { params: { query: { host: name, limit: 5 } } })),
  });
  const advisories = useAdvisories();
  const mine = (advisories.data ?? []).filter((a) => a.host_id === hostId);
  return (
    <section aria-labelledby="recent-title">
      <SectionHeading id="recent-title">Recent incidents and notices</SectionHeading>
      <Panel className={styles.card}>
        {incidents.isPending ? (
          <Loading label="Loading incidents" delay={300} />
        ) : incidents.isError ? (
          <LoadError error={incidents.error} onRetry={() => void incidents.refetch()} />
        ) : incidents.data.items.length === 0 && mine.length === 0 ? (
          <EmptyState>Nothing recent on this host.</EmptyState>
        ) : (
          <ul className={styles.list}>
            {incidents.data.items.map((i) => {
              const look = severityLook(i.severity);
              return (
                <li key={i.id}>
                  <Link className={styles.inlineLink} to={`/incidents/${i.id}`}>
                    {i.title}
                  </Link>
                  <span className={styles.meta}>
                    <StatusText tone={look.tone} icon={look.icon}>
                      {look.label}
                    </StatusText>
                    <span className={styles.soft}>
                      {i.status} · <Time at={i.last_firing_at} />
                    </span>
                  </span>
                </li>
              );
            })}
            {mine.map((a) => (
              <li key={a.id}>
                <b>{a.title}</b>
                <span className={styles.soft}>{a.detail}</span>
              </li>
            ))}
          </ul>
        )}
      </Panel>
    </section>
  );
}

/** The Overview tab. */
export function OverviewTab({ detail }: { detail: Detail }) {
  return (
    <div className={styles.tabBody}>
      <Recent name={detail.host.name} hostId={detail.host.id} />
      <Facts detail={detail} />
      <Profile name={detail.host.name} />
    </div>
  );
}
