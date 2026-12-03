/**
 * The record, newest first, under day headings, on one grid whose column names stay pinned under
 * the top bar. The first rows rise in once; a filter change swaps rows without rising again, and
 * an older page fades in below what is already there.
 */
import { useEffect, useState } from "react";
import { Button, Panel } from "../../ui/kit";
import { StitchBand } from "../../ui/Stitch";
import { describeError } from "../../ui/states";
import { dayLabel } from "../attention/format";
import { AuditRow, type HostNames } from "./AuditRow";
import { fold, type Placed } from "./runs";
import { RunRow } from "./RunRow";
import { useGlideOnGrow } from "./swap";
import type { Row } from "./words";
import styles from "./Audit.module.css";

type Day = { label: string; rows: Placed[] };

/** Rows grouped by local day, keeping their order. */
export function byDay(pages: readonly (readonly Row[])[], now: number): Day[] {
  const days: Day[] = [];
  let n = 0;
  pages.forEach((rows, page) => {
    for (const row of rows) {
      const label = dayLabel(Date.parse(row.at), now);
      const last = days[days.length - 1];
      const placed = { row, page, n: n++ };
      if (last && last.label === label) last.rows.push(placed);
      else days.push({ label, rows: [placed] });
    }
  });
  return days;
}

function Columns() {
  return (
    <div className={`${styles.row} ${styles.columns}`} aria-hidden="true">
      <span>When</span>
      <span>Who</span>
      <span>What happened</span>
      <span>About</span>
      <span />
    </div>
  );
}

/** The list. `more` loads the next page; `older` says how that is going. */
export function AuditList({
  pages,
  hosts,
  hasMore,
  older,
  more,
  filtered,
}: {
  filtered: boolean;
  pages: readonly (readonly Row[])[];
  hosts: HostNames;
  hasMore: boolean;
  older: { pending: boolean; error: unknown };
  more: () => void;
}) {
  const [now] = useState(() => Date.now());
  // Only the rows of the first paint rise in; later swaps stay still.
  const [settled, setSettled] = useState(false);
  useEffect(() => {
    const done = window.setTimeout(() => setSettled(true), 500);
    return () => window.clearTimeout(done);
  }, []);

  // An older page glides the panel open below the rows already there.
  const grow = useGlideOnGrow(pages.length);

  return (
    <div ref={grow}>
      <Panel as="section" className={styles.list} aria-label="Audit entries">
        <Columns />
        {byDay(pages, now).map((day) => (
          <section key={day.label} className={styles.day} aria-label={day.label}>
            <h2 className={styles.dayHead}>
              <StitchBand className={styles.band} />
              {day.label}
            </h2>
            <ul className={styles.rows}>
              {fold(day.rows).map((line) => {
                const first = line.kind === "one" ? line.item : line.items[0];
                if (!first) return null;
                // The first rows rise once; an older page's rows rise in as the panel opens for them.
                const rise = (!settled && first.n < 5) || first.page > 0;
                return (
                  <li
                    key={line.kind === "one" ? first.row.seq : `run-${first.row.seq}`}
                    className={rise ? styles.rise : undefined}
                  >
                    {line.kind === "one" ? (
                      <AuditRow row={first.row} hosts={hosts} />
                    ) : (
                      <RunRow items={line.items} hosts={hosts} />
                    )}
                  </li>
                );
              })}
            </ul>
          </section>
        ))}
        <footer className={styles.foot}>
          {hasMore ? (
            <Button
              icon="arrowDown"
              onClick={more}
              disabledReason={older.pending ? "Loading older entries…" : undefined}
            >
              {older.pending ? "Loading…" : "Show older"}
            </Button>
          ) : (
            <span className={`${styles.soft} ${styles.fadeIn}`}>
              {filtered ? "That is everything that matches." : "This is where the record starts."}
            </span>
          )}
          {Boolean(older.error) && !older.pending && (
            <span className={styles.stripError} role="alert">
              Older entries did not load: {describeError(older.error)}
            </span>
          )}
        </footer>
      </Panel>
    </div>
  );
}
