/**
 * A folded run of look-alike entries on the shared grid: the time it spans, who, how many and
 * what they were, in the most serious tone among them so a failure inside a run still shows.
 * It opens in place to the entries themselves, each of which opens as usual.
 */
import { useId, useState } from "react";
import { Link } from "react-router";
import { Collapse } from "../../ui/Collapse";
import { Icon } from "../../ui/icons";
import { RowButton, Tag } from "../../ui/kit";
import type { Tone } from "../../ui/Stitch";
import { clock } from "../attention/format";
import { AuditRow, type HostNames } from "./AuditRow";
import { refOf } from "./refs";
import { runSummary, type Placed } from "./runs";
import { groupOf, parseDetail, toneOf, whoOf } from "./words";
import styles from "./Audit.module.css";

const WEIGHT: Record<Tone, number> = { red: 4, ochre: 3, blue: 2, sage: 1, soft: 0 };

/** The most serious tone among `tones`. */
export function worstTone(tones: readonly Tone[]): Tone {
  return tones.reduce<Tone>((worst, t) => (WEIGHT[t] > WEIGHT[worst] ? t : worst), "soft");
}

/** The run. `items` are newest first. */
export function RunRow({ items, hosts }: { items: readonly Placed[]; hosts: HostNames }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  const rows = items.map((i) => i.row);
  const newest = rows[0];
  const oldest = rows[rows.length - 1];
  if (!newest || !oldest) return null;
  const group = groupOf(newest.kind);
  const who = whoOf(newest.actor);
  const tone = worstTone(rows.map((r) => toneOf(r.kind)));
  const summary = runSummary(rows);
  const shown = summary.slice(0, 2);
  const rest = summary.length - shown.length;
  // The link every entry shares, if they all point at the same page.
  const refs = rows.map((r) => refOf(r, parseDetail(r.detail)));
  const ref = refs.every((r) => r && r.to === refs[0]?.to) ? refs[0] : null;

  return (
    <div className={styles.entry} data-open={open || undefined}>
      <div className={`${styles.row} ${styles.run}`} data-tone={tone}>
        <span className={styles.when}>
          <time dateTime={newest.at}>{clock(newest.at)}</time>
          <small>
            from <time dateTime={oldest.at}>{clock(oldest.at)}</time>
          </small>
        </span>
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
            {rows.length} {group.label.toLowerCase()} entries
          </RowButton>
          <span className={styles.kind}>
            <Tag outline tone={tone} icon={group.icon}>
              {group.one}
            </Tag>
          </span>
          <small className={styles.runSummary}>
            {shown.map((s) => `${s.text}${s.count > 1 ? ` ×${s.count}` : ""}`).join(" · ")}
            {rest > 0 && ` · ${rest} more ${rest === 1 ? "kind" : "kinds"}`}
          </small>
        </span>
        <span className={styles.about}>
          {ref && (
            <Link className={styles.aboutLink} to={ref.to}>
              {ref.label}
            </Link>
          )}
        </span>
        <Icon name="chevronDown" className={styles.chevron} />
      </div>
      <Collapse open={open}>
        <ul id={id} className={`${styles.rows} ${styles.runRows}`} aria-label="Entries in this run">
          {items.map(({ row }) => (
            <li key={row.seq}>
              <AuditRow row={row} hosts={hosts} />
            </li>
          ))}
        </ul>
      </Collapse>
    </div>
  );
}
