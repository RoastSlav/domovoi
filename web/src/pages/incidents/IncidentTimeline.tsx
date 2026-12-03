/**
 * Everything that happened to the incident, oldest first: firings, state changes, people's
 * actions and investigations, on a running-stitch line with a stitched badge per entry.
 */
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Panel, SectionHeading } from "../../ui/kit";
import { StitchedBadge } from "../../ui/Stitch";
import { EmptyState } from "../../ui/states";
import { timelineLook, timelineSummary } from "./tone";
import { relative } from "./Time";
import styles from "./Timeline.module.css";

type Entry = Schemas["TimelineEntryDto"];

function dayOf(iso: string): string {
  return new Date(iso).toLocaleDateString([], { weekday: "short", day: "numeric", month: "short" });
}

function clockOf(iso: string): string {
  return new Date(iso).toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
  });
}

/** Groups entries by calendar day, keeping their order. */
function byDay(entries: Entry[]): Array<{ day: string; entries: Entry[] }> {
  const days: Array<{ day: string; entries: Entry[] }> = [];
  for (const entry of entries) {
    const day = dayOf(entry.at);
    const last = days[days.length - 1];
    if (last && last.day === day) {
      last.entries.push(entry);
    } else {
      days.push({ day, entries: [entry] });
    }
  }
  return days;
}

/** The incident's timeline in its own panel. */
export function IncidentTimeline({ entries }: { entries: Entry[] }) {
  return (
    <section aria-labelledby="timeline-title">
      <SectionHeading
        id="timeline-title"
        note={`${entries.length} ${entries.length === 1 ? "entry" : "entries"}`}
      >
        Timeline
      </SectionHeading>
      <Panel className={styles.panel}>
        {entries.length === 0 ? (
          <EmptyState>Nothing recorded yet.</EmptyState>
        ) : (
          <ol className={`${styles.route} stagger`}>
            {byDay(entries).map(({ day, entries: dayEntries }) => (
              <li key={day} className={styles.dayGroup}>
                <p className={styles.day}>
                  <span>{day}</span>
                </p>
                <ol>
                  {dayEntries.map((entry, i) => {
                    const look = timelineLook(entry.kind);
                    return (
                      <li key={`${entry.at}-${i}`} className={styles.entry}>
                        <time dateTime={entry.at} className={styles.time}>
                          {clockOf(entry.at)}
                        </time>
                        <span className={styles.node}>
                          <StitchedBadge tone={look.tone} label={look.label}>
                            <Icon name={look.icon} size={15} />
                          </StitchedBadge>
                        </span>
                        <span className={styles.text}>
                          <span className={styles.what}>
                            <b>{look.label}</b>
                            <span className={styles.ago}>{relative(entry.at)}</span>
                          </span>
                          <span className={styles.summary}>{timelineSummary(entry.summary)}</span>
                        </span>
                      </li>
                    );
                  })}
                </ol>
              </li>
            ))}
          </ol>
        )}
      </Panel>
    </section>
  );
}
