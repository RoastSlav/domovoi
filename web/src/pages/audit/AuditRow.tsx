/**
 * One audit entry on the shared grid: when, who, what happened, what it is about. The sentence
 * is the row's button and opens the entry in place: its fields in words, then the raw record
 * (kind, actor, subject, entry number, hash) in mono for copying. Links in About stay links.
 */
import { useId, useState } from "react";
import { Link } from "react-router";
import { CopyButton } from "../../ui/CopyButton";
import { Collapse } from "../../ui/Collapse";
import { Icon, type IconName } from "../../ui/icons";
import { HostName, RowButton, Tag } from "../../ui/kit";
import { clock } from "../attention/format";
import { absolute } from "../incidents/Time";
import { DetailFields } from "./DetailFields";
import { hostIdOf, refOf, shortSubject } from "./refs";
import { groupOf, parseDetail, sentence, toneOf, whoOf, type Row } from "./words";
import styles from "./Audit.module.css";

/** What the row needs to name hosts: id to name and icon. */
export type HostNames = ReadonlyMap<string, { name: string; icon: IconName }>;

/** The row. */
export function AuditRow({ row, hosts }: { row: Row; hosts: HostNames }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  const d = parseDetail(row.detail);
  const tone = toneOf(row.kind);
  const group = groupOf(row.kind);
  const who = whoOf(row.actor);
  const hostId = hostIdOf(row, d);
  const host = hostId ? hosts.get(hostId) : undefined;
  const ref = refOf(row, d);

  return (
    <div className={styles.entry} data-open={open || undefined}>
      <div className={styles.row} data-tone={tone}>
        <time className={styles.when} dateTime={row.at}>
          {clock(row.at)}
        </time>
        <span className={styles.who}>
          <Icon name={who.icon} size={14} />
          <span>
            {who.name}
            {who.part && <small>{who.part}</small>}
          </span>
        </span>
        <span className={styles.what}>
          <RowButton
            className={styles.open}
            aria-expanded={open}
            aria-controls={id}
            onClick={() => setOpen(!open)}
          >
            {sentence(row, d)}
          </RowButton>
          <span className={styles.kind}>
            <Tag outline tone={tone} icon={group.icon}>
              {group.one}
            </Tag>
          </span>
        </span>
        <span className={styles.about}>
          {hostId &&
            (host ? (
              <Link className={styles.aboutLink} to={`/hosts/${encodeURIComponent(host.name)}`}>
                <Icon name={host.icon} size={14} />
                <HostName>{host.name}</HostName>
              </Link>
            ) : (
              <span className={styles.soft}>a removed host</span>
            ))}
          {ref && (
            <Link className={styles.aboutLink} to={ref.to}>
              {ref.label}
            </Link>
          )}
          {!hostId && !ref && <span className={styles.soft}>{shortSubject(row.subject)}</span>}
        </span>
        <Icon name="chevronDown" className={styles.chevron} />
      </div>
      <Collapse open={open}>
        <div className={styles.detailPad}>
          <div id={id} className={styles.detail} role="region" aria-label="Entry details">
            <DetailFields detail={d} raw={row.detail} hosts={hosts} />
            {row.detail_truncated && (
              <p className={styles.cut}>
                <Icon name="info" size={14} /> The hub cut this detail at 4 KB; the full entry is in
                the hub's database.
              </p>
            )}
            <dl className={styles.record}>
              <div>
                <dt>Recorded</dt>
                <dd>{absolute(row.at)}</dd>
              </div>
              <div>
                <dt>Entry</dt>
                <dd className={styles.mono}>#{row.seq}</dd>
              </div>
              <div>
                <dt>Kind</dt>
                <dd className={styles.mono}>{row.kind}</dd>
              </div>
              <div>
                <dt>By</dt>
                <dd className={styles.mono}>{row.actor}</dd>
              </div>
              <div>
                <dt>About</dt>
                <dd className={styles.mono}>{row.subject}</dd>
              </div>
              <div className={styles.hash}>
                <dt>Hash</dt>
                <dd>
                  {row.hash ? (
                    <>
                      <span className={styles.mono}>{row.hash.slice(0, 16)}…</span>
                      <CopyButton text={row.hash} label="Copy the hash" variant="link" />
                    </>
                  ) : (
                    <Tag tone="red" icon="alert">
                      Lost its hash
                    </Tag>
                  )}
                </dd>
              </div>
            </dl>
          </div>
        </div>
      </Collapse>
    </div>
  );
}
