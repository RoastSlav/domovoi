/** The card: what happened, the likely cause and the next step, as the model wrote them. */
import type { Schemas } from "../../api/client";
import { Panel, SectionHeading } from "../../ui/kit";
import { EmptyState } from "../../ui/states";
import styles from "./Sections.module.css";

/** The narrative card of an incident, with the report's cause and the manual steps. */
export function CardSection({ detail }: { detail: Schemas["IncidentDetail"] }) {
  const { card, report } = detail;
  const nextStep = card.next_step ?? report?.next_step;
  const steps = report?.manual_steps ?? [];

  return (
    <section aria-labelledby="card-title">
      <SectionHeading id="card-title" note={card.badge}>
        What happened
      </SectionHeading>
      <Panel className={styles.card}>
        <p className={styles.headline}>{card.headline}</p>
        {card.bullets.length > 0 && (
          <ul className={styles.bullets}>
            {card.bullets.map((bullet, i) => (
              <li key={i}>{bullet}</li>
            ))}
          </ul>
        )}
        {report?.cause ? (
          <div className={styles.block}>
            <h3>Likely cause</h3>
            <p>{report.cause}</p>
          </div>
        ) : (
          !report && (
            <EmptyState>No investigation report yet, so there is no likely cause.</EmptyState>
          )
        )}
        {nextStep && (
          <div className={styles.block}>
            <h3>Next step</h3>
            <p>{nextStep}</p>
          </div>
        )}
        {steps.length > 0 && (
          <div className={styles.block}>
            <h3>Steps to do by hand</h3>
            <ol className={styles.steps}>
              {steps.map((step, i) => (
                <li key={i}>{step}</li>
              ))}
            </ol>
          </div>
        )}
        {card.details && (
          <details className={styles.more}>
            <summary>More detail</summary>
            <p>{card.details}</p>
          </details>
        )}
      </Panel>
    </section>
  );
}
