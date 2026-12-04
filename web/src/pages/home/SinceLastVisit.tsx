/** The night round: what happened since the owner last looked, by day, ending at Now. */
import { Fragment, useMemo } from "react";
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { localizeTimes } from "../../ui/localTimes";
import { DomovoiMark } from "../../ui/Domovoi";
import { Icon } from "../../ui/icons";
import { HostName, Panel, SectionHeading, Tag } from "../../ui/kit";
import { StitchedBadge } from "../../ui/Stitch";
import { LoadError, Loading } from "../../ui/states";
import { clock, countWord, dayLabel, duration } from "../attention/format";
import { buildTimeline, useTimelineSources, type Explained, type TimelineEvent } from "./timeline";
import { useLastVisit } from "./useLastVisit";
import styles from "./SinceLastVisit.module.css";

const SHOWN = 12;

function EventRow({ event }: { event: TimelineEvent }) {
  return (
    <li className={styles.event}>
      <time dateTime={new Date(event.at).toISOString()}>{clock(event.at)}</time>
      <StitchedBadge tone={event.look.tone} label={event.look.label}>
        <Icon name={event.look.icon} size={15} />
      </StitchedBadge>
      <div className={styles.text}>
        <div className={styles.t1}>
          <span className={styles.what}>
            {event.host && <HostName>{event.host}</HostName>}
            {event.what}
          </span>
          <Tag outline tone={event.look.tone} icon={event.look.icon}>
            {event.look.label}
          </Tag>
        </div>
        <div className={styles.t2}>{localizeTimes(event.detail)}</div>
      </div>
    </li>
  );
}

function ExplainedRow({ explained }: { explained: Explained }) {
  return (
    <li className={styles.event}>
      <details className={styles.explained}>
        <summary>
          <time dateTime={new Date(explained.at).toISOString()}>×{explained.count}</time>
          <StitchedBadge tone="soft" label="Explained">
            <Icon name="shield" size={15} />
          </StitchedBadge>
          <div className={styles.text}>
            <div className={styles.t1}>
              <span className={styles.what}>
                <b>
                  {explained.count} {explained.count === 1 ? "event" : "events"} explained
                </b>
                &nbsp;<span className={styles.soft}>by known conditions</span>
              </span>
              <Icon name="chevron" className={styles.chev} />
            </div>
            <div className={styles.t2}>{explained.lines.slice(0, 3).join(" · ")}</div>
          </div>
        </summary>
        <ul className={styles.lines}>
          {explained.lines.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      </details>
    </li>
  );
}

type Props = {
  hosts: readonly Schemas["HostDto"][];
  needs: number;
  now: number;
  className?: string;
};

/** The right-hand column of Home. */
export function SinceLastVisit({ hosts, needs, now, className }: Props) {
  const since = useLastVisit();
  const sources = useTimelineSources();
  const queries = [sources.audit, sources.recent, sources.resolved, sources.explained];
  const failed = queries.find((query) => query.isError);
  const pending = queries.some((query) => query.isPending);

  const timeline = useMemo(
    () =>
      buildTimeline({
        since,
        audit: sources.audit.data?.items ?? [],
        incidents: [...(sources.recent.data?.items ?? []), ...(sources.resolved.data?.items ?? [])],
        explained: sources.explained.data ?? [],
        hosts,
      }),
    [
      since,
      sources.audit.data,
      sources.recent.data,
      sources.resolved.data,
      sources.explained.data,
      hosts,
    ],
  );

  const total = timeline.events.length + (timeline.explained ? 1 : 0);
  const events = timeline.events.slice(-SHOWN);
  const explained = timeline.explained;
  const entries: (TimelineEvent | Explained)[] = [...events, ...(explained ? [explained] : [])];
  entries.sort((a, b) => a.at - b.at);
  const sinceText = `${dayLabel(since, now).toLowerCase()} ${clock(since)}`;
  const needText =
    needs === 0
      ? "nothing needs you"
      : `${countWord(needs).toLowerCase()} ${needs === 1 ? "thing needs" : "things need"} you`;

  // A day heading goes before the first entry of each day.
  const labels = [since, ...entries.map((entry) => entry.at), now].map((at) => dayLabel(at, now));
  const day = (index: number) =>
    index === 0 || labels[index] !== labels[index - 1] ? (
      <li className={styles.day}>
        <span>{labels[index]}</span>
      </li>
    ) : null;

  return (
    <Panel
      as="aside"
      className={`${styles.round} ${className ?? ""}`}
      aria-labelledby="since-title"
    >
      <SectionHeading id="since-title">Since your last visit</SectionHeading>
      <p className={styles.sum}>
        Away {duration(now - since)} · {total} {total === 1 ? "event" : "events"}
      </p>
      {failed ? (
        <LoadError
          error={failed.error}
          onRetry={() => queries.forEach((q) => q.isError && void q.refetch())}
        />
      ) : pending ? (
        <Loading label="Reading the night's log" />
      ) : (
        <ol className={`${styles.route} stagger`}>
          {day(0)}
          <li className={styles.event}>
            <time dateTime={new Date(since).toISOString()}>{clock(since)}</time>
            <StitchedBadge tone="soft" label="Start">
              <Icon name="leave" size={15} />
            </StitchedBadge>
            <div className={styles.text}>
              <div className={styles.t1}>
                <b>You left</b>
              </div>
              <div className={styles.t2}>The round begins</div>
            </div>
          </li>
          {entries.map((entry, i) => (
            <Fragment key={entry.key}>
              {day(i + 1)}
              {entry === explained ? (
                <ExplainedRow explained={explained} />
              ) : (
                <EventRow event={entry as TimelineEvent} />
              )}
            </Fragment>
          ))}
          {day(entries.length + 1)}
          <li className={`${styles.event} ${styles.now}`}>
            <time dateTime={new Date(now).toISOString()}>{clock(now)}</time>
            <StitchedBadge tone="red" size="large" label="Domovoi on watch">
              <DomovoiMark size={26} />
            </StitchedBadge>
            <div className={styles.text}>
              <div className={styles.t1}>
                <b>Now</b>
                <Tag outline tone="red" icon="clock">
                  On watch
                </Tag>
              </div>
              <div className={styles.t2}>
                {hosts.length} {hosts.length === 1 ? "host" : "hosts"} watched · {needText}
              </div>
            </div>
          </li>
        </ol>
      )}
      <div className={styles.foot}>
        <span>
          {timeline.events.length > SHOWN
            ? `Showing the latest ${SHOWN} · since `
            : "Showing since "}
          {sinceText}
        </span>
        <Link to="/audit">Full history →</Link>
      </div>
    </Panel>
  );
}
