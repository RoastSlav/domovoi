/** The top of an operation: its status, goal, where it acts, how long it has taken, and controls. */
import { useState } from "react";
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { HostName, Panel, StatusText, Tag } from "../../ui/kit";
import { ShortId } from "../../ui/ShortId";
import { StitchedTile } from "../../ui/Stitch";
import { localizeTimes } from "../../ui/localTimes";
import { Time } from "../incidents/Time";
import { OperationControls } from "./OperationControls";
import { kindWord } from "./OperationTable";
import { operationLook, pauseWords, waitsOnYou } from "./tone";
import { useNow } from "../attention/useNow";
import styles from "./OperationPage.module.css";

/** A length of time in plain words, such as "4 min" or "1 h 20 min". */
export function duration(seconds: number): string {
  if (seconds < 60) return `${Math.max(0, Math.round(seconds))} s`;
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  return rest ? `${hours} h ${rest} min` : `${hours} h`;
}

/** Seconds between two times, or until now when the second is missing. */
export function between(from: string, to?: string | null): number {
  return ((to ? new Date(to).getTime() : Date.now()) - new Date(from).getTime()) / 1000;
}

/** The operation header panel, raised while it waits on the owner. */
export function OperationHeader({
  detail,
  hostName,
}: {
  detail: Schemas["OperationDetailDto"];
  hostName: (id: string) => string;
}) {
  const { operation, trace } = detail;
  const look = operationLook(operation.status);
  const started = operation.started_at;
  const [seen] = useState(look.label);
  // "Running for" counts up on screen until the operation ends.
  useNow(1000, Boolean(started) && !operation.ended_at);

  return (
    <Panel
      level={waitsOnYou(operation) ? 2 : 1}
      as="section"
      className={styles.header}
      aria-labelledby="operation-title"
    >
      <Link to="/operations" className={styles.back}>
        <Icon name="back" />
        Operations
      </Link>
      <div className={styles.identity}>
        <StitchedTile tone={look.tone} label={look.label}>
          <Icon name={look.icon} size={20} />
        </StitchedTile>
        <h1 id="operation-title" className={styles.title}>
          {operation.goal}
        </h1>
      </div>
      <p className={styles.where}>
        {/* A status that changes while the page is open pops once into place. */}
        <span key={look.label} className={seen !== look.label ? "pop" : undefined}>
          <Tag tone={look.tone} icon={look.icon}>
            {look.label}
          </Tag>
        </span>
        {operation.status === "paused" && (
          <StatusText tone="ochre" icon="info">
            {pauseWords(operation.pause_reason)}
          </StatusText>
        )}
        {operation.hosts.map((h) => (
          <HostName key={h}>{hostName(h)}</HostName>
        ))}
        <span>{kindWord(operation.kind)}</span>
        {trace.operation.pinned.map((p) => (
          <span key={`${p.host}-${p.check}-${p.target ?? ""}`} className={styles.soft}>
            {p.check}
            {p.target ? ` on ${p.target}` : ""}
          </span>
        ))}
        {operation.incidents.map((id, i) => (
          <Link key={id} to={`/incidents/${id}`} className={styles.inlineLink}>
            {operation.incidents.length > 1 ? `Incident ${i + 1}` : "Open the incident"}
          </Link>
        ))}
        <ShortId id={operation.id} what="Operation" />
      </p>
      <dl className={styles.times}>
        <div>
          <dt>Started</dt>
          <dd>{started ? <Time at={started} /> : "Not yet"}</dd>
        </div>
        <div>
          <dt>{operation.ended_at ? "Took" : "Running for"}</dt>
          <dd>{started ? duration(between(started, operation.ended_at)) : "–"}</dd>
        </div>
        {operation.ended_at && operation.end_reason && (
          <div className={styles.endReason}>
            <dt>Why it ended</dt>
            <dd>{localizeTimes(operation.end_reason)}</dd>
          </div>
        )}
        <div>
          <dt>Cycle</dt>
          <dd>{operation.cycle + 1}</dd>
        </div>
        <div>
          <dt>Last change</dt>
          <dd>
            <Time at={operation.updated_at} />
          </dd>
        </div>
      </dl>
      <OperationControls operation={operation} limits={trace.operation.budgets.limits} />
    </Panel>
  );
}
