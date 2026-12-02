/**
 * Health now: the host's latest readings, one card per check, each reading set against that
 * check's levels on a stitched meter. A card's title opens the check's settings, so a reading
 * always leads to what decides when it warns.
 */
import { Fragment } from "react";
import { Link } from "react-router";
import { Icon } from "../../ui/icons";
import { Panel, SectionHeading } from "../../ui/kit";
import { Meter } from "../../ui/Meter";
import { StitchedTile } from "../../ui/Stitch";
import { EmptyState } from "../../ui/states";
import { Time } from "../incidents/Time";
import type { HealthGroup } from "./health";
import styles from "./Overview.module.css";

const WORD = { red: "Critical", ochre: "Near a level", sage: "Fine", blue: "Fine", soft: "Fine" };

/** A path such as /home/me/mnt/disk breaks only after its slashes. */
function breakable(name: string) {
  const parts = name.split("/");
  return parts.map((p, i) => (
    <Fragment key={i}>
      {p}
      {i < parts.length - 1 && (
        <>
          /<wbr />
        </>
      )}
    </Fragment>
  ));
}

function latest(group: HealthGroup): string {
  return group.readings.reduce((a, r) => (r.at > a ? r.at : a), group.readings[0]!.at);
}

function Card({ group }: { group: HealthGroup }) {
  return (
    <Panel
      as="section"
      className={`${styles.healthCard} ${group.readings.length > 2 ? styles.healthWide : ""}`}
      aria-label={group.title}
    >
      <header className={styles.healthHead}>
        <StitchedTile tone={group.tone} label={`${group.title}: ${WORD[group.tone]}`}>
          <Icon name={group.icon} size={18} />
        </StitchedTile>
        <div>
          <h3>{group.title}</h3>
          <small>
            <Time at={latest(group)} />
          </small>
        </div>
        {group.check && (
          <Link
            className={styles.levelsLink}
            to={`?tab=checks&check=${encodeURIComponent(group.check)}`}
          >
            Levels
            <Icon name="chevron" size={14} />
          </Link>
        )}
      </header>
      <ul className={styles.readings}>
        {group.readings.map((r) => (
          <li key={r.name} className={styles[`reading_${r.tone}`]}>
            <div className={styles.readingLine}>
              <span className={styles.readingName}>{breakable(r.name)}</span>
              <b>{r.value}</b>
            </div>
            {r.meter && (
              <Meter
                fill={r.meter.fill}
                tone={r.tone}
                zones={r.meter.zones}
                label={r.meter.label}
              />
            )}
            {r.sub && <small>{r.sub}</small>}
          </li>
        ))}
      </ul>
    </Panel>
  );
}

/** The Health now section. */
export function HealthNow({ groups }: { groups: readonly HealthGroup[] }) {
  return (
    <section aria-labelledby="health-title" className={styles.block}>
      <SectionHeading id="health-title" note="against each check's levels">
        Health now
      </SectionHeading>
      {groups.length === 0 ? (
        <Panel className={styles.pad}>
          <EmptyState>Nothing reported yet. Agents send their readings every hour.</EmptyState>
        </Panel>
      ) : (
        <div className={styles.healthGrid}>
          {groups.map((g) => (
            <Card key={g.check || "other"} group={g} />
          ))}
        </div>
      )}
    </section>
  );
}
