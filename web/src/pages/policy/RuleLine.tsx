/**
 * One rule as a row of columns that every rule shares: what Domovoi then does, what it covers
 * (bold, with the names it targets in mono), when it applies, and the rule's own name, note and
 * state (locked, on trial, switched off, recorded only, how it changed in a draft). A draft adds
 * its actions in a last column. `RuleColumns` names the columns once above the rows.
 */
import type { ReactNode } from "react";
import { Icon } from "../../ui/icons";
import { Tag } from "../../ui/kit";
import { UNATTENDED } from "./names";
import type { Rule } from "./queries";
import { outcomeLook, ruleTone } from "./tone";
import { ruleSentence, type Names } from "./words";
import styles from "./Policy.module.css";

/** How a rule changed in a draft, against what it replaces. */
export type Mark = "added" | "changed" | "removed";

/** Whether an allowing rule can ever act alone: only restarts and source blocks can. */
export function recordedOnly(rule: Rule): boolean {
  if (rule.outcome !== "allow") return false;
  return !(rule.capability.kind === "contract" && UNATTENDED.has(rule.capability.contract));
}

/** Whether a rule really lets Domovoi act without asking: on, enforced, and able to run alone. */
export function actsAlone(rule: Rule): boolean {
  return rule.outcome === "allow" && rule.enabled && !rule.shadow && !recordedOnly(rule);
}

/** The column names, once above a list of rows; `actions` leaves room for a draft's buttons. */
export function RuleColumns({ actions }: { actions?: boolean }) {
  return (
    <div
      className={`${styles.line} ${styles.columns} ${actions ? styles.withActions : ""}`}
      aria-hidden="true"
    >
      <span>Then</span>
      <span>Covers</span>
      <span>Only when</span>
      <span>Rule</span>
      {actions && <span className={styles.actions} />}
    </div>
  );
}

/** The rule's row. */
export function RuleLine({
  rule,
  names,
  zone,
  mark,
  suspended,
  actions,
}: {
  rule: Rule;
  names: Names;
  zone: string;
  mark?: Mark;
  /** The breaker is open for this rule: it stays on hold until reset. */
  suspended?: boolean;
  actions?: ReactNode;
}) {
  const s = ruleSentence(rule, names, zone);
  const look = outcomeLook(rule.outcome, rule.locked);
  return (
    <div
      className={`${styles.line} ${rule.enabled ? "" : styles.off} ${actions ? styles.withActions : ""}`}
      data-tone={suspended ? "red" : mark === "removed" ? undefined : ruleTone(rule)}
    >
      <div className={styles.verdict}>
        <Tag tone={look.tone} icon={look.icon}>
          {look.label}
        </Tag>
      </div>
      <div className={styles.covers}>
        <b>{s.action}</b>
        {s.targets && <span className={styles.mono}>{s.targets}</span>}
      </div>
      <ul className={styles.when} aria-label="Only when">
        {s.conditions.length === 0 ? (
          <li className={styles.soft}>Always</li>
        ) : (
          s.conditions.map((c) => <li key={c}>{c.charAt(0).toUpperCase() + c.slice(1)}</li>)
        )}
      </ul>
      <div className={styles.ruleCell}>
        <span className={styles.mono}>{rule.id}</span>
        {rule.note && <small className={styles.soft}>{rule.note}</small>}
        <span className={styles.lineMeta}>
          <StateTags rule={rule} mark={mark} suspended={suspended} />
        </span>
      </div>
      {actions && <div className={styles.actions}>{actions}</div>}
    </div>
  );
}

/** What is unusual about a rule right now: new or changed in a draft, on hold, off, on trial. */
function StateTags({ rule, mark, suspended }: { rule: Rule; mark?: Mark; suspended?: boolean }) {
  return (
    <>
      {mark === "added" && (
        <Tag tone="blue" icon="note" outline>
          New
        </Tag>
      )}
      {mark === "changed" && (
        <Tag tone="blue" icon="note" outline>
          Changed
        </Tag>
      )}
      {mark === "removed" && (
        <Tag tone="soft" icon="trash" outline>
          Removed
        </Tag>
      )}
      {suspended && (
        <Tag tone="red" icon="pause">
          On hold
        </Tag>
      )}
      {!rule.enabled && (
        <Tag tone="soft" icon="stop" outline>
          Off
        </Tag>
      )}
      {rule.shadow && (
        <Tag tone="soft" icon="timeline" outline>
          Trial
        </Tag>
      )}
      {recordedOnly(rule) && !rule.shadow && (
        <span className={styles.hint}>
          <Icon name="info" size={13} />
          recorded only
        </span>
      )}
    </>
  );
}
