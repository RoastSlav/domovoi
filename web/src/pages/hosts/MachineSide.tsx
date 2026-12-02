/**
 * The side of the Overview: the machine in a few facts from its profile, and what changed on it
 * since the profile was first collected, on a running-stitch thread.
 */
import { Link } from "react-router";
import { Icon } from "../../ui/icons";
import { Panel, SectionHeading } from "../../ui/kit";
import { EmptyState } from "../../ui/states";
import { Time } from "../incidents/Time";
import { gib } from "./health";
import type { ParsedProfile } from "./profile";
import styles from "./Overview.module.css";

function Facts({ parsed, upFor }: { parsed: ParsedProfile; upFor: string | null }) {
  const [system, kernel] = (parsed.system ?? "").split(/,\s*kernel\s+/);
  const v = parsed.vitals;
  const rows: [string, string | null][] = [
    ["System", system || null],
    ["Kernel", kernel ?? null],
    ["Hardware", parsed.hardware],
    ["Up for", upFor ?? v.uptime],
    ["Load", v.load ? `${v.load.split(/\s+/).join(" · ")}  (1, 5, 15 min)` : null],
    ["Swap", v.swap ? `${gib(v.swap.usedGib)} used of ${gib(v.swap.totalGib)}` : null],
    ["Agent", parsed.agent],
  ];
  return (
    <dl className={styles.machine}>
      {rows
        .filter((r): r is [string, string] => Boolean(r[1]))
        .map(([k, val]) => (
          <div key={k}>
            <dt>{k}</dt>
            <dd>{val}</dd>
          </div>
        ))}
    </dl>
  );
}

/** The side column. `parsed` is null while there is no profile yet. */
export function MachineSide({
  parsed,
  collectedAt,
  upFor,
}: {
  parsed: ParsedProfile | null;
  collectedAt: string | null;
  /** From the live uptime fact, fresher than the profile's. */
  upFor: string | null;
}) {
  return (
    <div className={styles.side}>
      <section aria-labelledby="machine-title" className={styles.block}>
        <SectionHeading
          id="machine-title"
          note={collectedAt ? <Time at={collectedAt} /> : undefined}
        >
          This machine
        </SectionHeading>
        <Panel className={styles.pad}>
          {parsed ? (
            <Facts parsed={parsed} upFor={upFor} />
          ) : (
            <EmptyState>No profile yet. The hub collects one when the agent connects.</EmptyState>
          )}
          <Link className={styles.moreLink} to="?tab=profile">
            {parsed ? "The full profile" : "Profile"}
            <Icon name="chevron" size={14} />
          </Link>
        </Panel>
      </section>
      {parsed && (
        <section aria-labelledby="changes-title" className={styles.block}>
          <SectionHeading id="changes-title" note="since the profile began">
            What changed
          </SectionHeading>
          <Panel className={styles.pad}>
            {parsed.changes.length === 0 ? (
              <EmptyState>Nothing changed since it was first collected.</EmptyState>
            ) : (
              <ol className={styles.thread}>
                {parsed.changes
                  .slice(-8)
                  .reverse()
                  .map((c) => (
                    <li key={`${c.at}${c.what}`}>
                      <span className={styles.knot} aria-hidden="true" />
                      <span>{c.what}</span>
                      <small>
                        <Time at={c.at} />
                      </small>
                    </li>
                  ))}
              </ol>
            )}
          </Panel>
        </section>
      )}
    </div>
  );
}
