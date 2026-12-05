/**
 * What happened: the headline and key facts, then the likely cause and the next step side by
 * side, the steps to do by hand, and more detail folded away. When the report is older than the
 * incident, a strip says so and when it was written, instead of a prefix inside the headline.
 */
import { useState } from "react";
import type { Schemas } from "../../api/client";
import { localizeTimes } from "../../ui/localTimes";
import { Collapse } from "../../ui/Collapse";
import { Icon } from "../../ui/icons";
import { Markdown } from "../../ui/Markdown";
import { Panel, RowButton, SectionHeading } from "../../ui/kit";
import { EmptyState } from "../../ui/states";
import styles from "./Card.module.css";

/** The hub dates a superseded line as "As of 08:13 UTC, superseded (since updated): text". */
const DATED =
  /^As of (\d\d:\d\d (?:[A-Za-z]{2,6}|[+-]\d{2,4})), superseded \((now resolved|since updated)\): ([\s\S]*)$/;

/** A report line without its date, and the date and reason when it was superseded. */
export function undated(text: string): { text: string; at: string | null; why: string | null } {
  const m = text.match(DATED);
  return m
    ? { text: localizeTimes(m[3]!), at: localizeTimes(m[1]!), why: m[2]! }
    : { text: localizeTimes(text), at: null, why: null };
}

/** The narrative card of an incident, with the report's cause and the manual steps. */
export function CardSection({ detail }: { detail: Schemas["IncidentDetail"] }) {
  const { card, report } = detail;
  const [more, setMore] = useState(false);
  const headline = undated(card.headline);
  const next = undated(card.next_step ?? report?.next_step ?? "");
  const steps = report?.manual_steps ?? [];

  return (
    <section aria-labelledby="card-title">
      <SectionHeading id="card-title">What happened</SectionHeading>
      <Panel className={styles.card}>
        {headline.at && (
          <p className={styles.dated}>
            <Icon name="clock" size={14} />
            <span>
              Written at {headline.at}.{" "}
              {headline.why === "now resolved"
                ? "The incident has resolved since."
                : "The incident has changed since; investigate again for a fresh report."}
            </span>
          </p>
        )}
        <p className={styles.headline}>{localizeTimes(headline.text)}</p>
        {card.bullets.length > 0 && (
          <Markdown text={card.bullets.map((b) => `- ${b}`).join("\n")} />
        )}
        {report?.cause || next.text ? (
          <div className={styles.pair}>
            {report?.cause && (
              <div className={styles.block}>
                <h3>
                  <Icon name="question" size={14} />
                  Likely cause
                </h3>
                <Markdown text={localizeTimes(report.cause)} />
              </div>
            )}
            {next.text && (
              <div className={`${styles.block} ${styles.next}`}>
                <h3>
                  <Icon name="chevron" size={14} />
                  Next step
                </h3>
                <Markdown text={next.text} />
              </div>
            )}
          </div>
        ) : (
          !report && (
            <EmptyState>No investigation report yet, so there is no likely cause.</EmptyState>
          )
        )}
        {steps.length > 0 && (
          <div className={styles.handSteps}>
            <h3>Steps to do by hand</h3>
            <ol>
              {steps.map((step, i) => (
                <li key={i}>
                  <span className={styles.stepNo} aria-hidden="true">
                    {i + 1}
                  </span>
                  <Markdown text={step} />
                </li>
              ))}
            </ol>
          </div>
        )}
        {card.details && (
          <div className={styles.more}>
            <RowButton
              className={styles.moreToggle}
              aria-expanded={more}
              onClick={() => setMore(!more)}
            >
              <Icon name="chevronDown" size={14} />
              {more ? "Less detail" : "More detail"}
            </RowButton>
            <Collapse open={more}>
              <div className={styles.moreBody}>
                <Markdown text={card.details} />
              </div>
            </Collapse>
          </div>
        )}
      </Panel>
    </section>
  );
}
