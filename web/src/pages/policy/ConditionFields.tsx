/**
 * When a rule applies: a time window, an hourly limit, a bound on an argument, a fact that must
 * hold, how long a permission lasts. Each is a short row of fields with its own Remove; the add
 * buttons offer only what makes sense to add again.
 */
import { useId } from "react";
import { Collapse } from "../../ui/Collapse";
import { Button } from "../../ui/kit";
import { Select } from "../../ui/fields";
import { browserZone, localClockToUtc, utcClockToLocal } from "../../ui/localTimes";
import type { Rule } from "./queries";
import styles from "./Policy.module.css";

type Condition = NonNullable<Rule["conditions"]>[number];

const ADD: { kind: Condition["kind"]; label: string; make: () => Condition; repeat?: boolean }[] = [
  {
    kind: "time_window",
    label: "Time window",
    make: () => ({ kind: "time_window", start: "02:00", end: "06:00" }),
  },
  { kind: "max_rate", label: "Hourly limit", make: () => ({ kind: "max_rate", max_per_hour: 3 }) },
  {
    kind: "arg_constraint",
    label: "Argument limit",
    repeat: true,
    make: () => ({ kind: "arg_constraint", arg: "", op: "int_at_most", value: 0 }),
  },
  {
    kind: "requires_fact",
    label: "Needs a fact",
    repeat: true,
    make: () => ({ kind: "requires_fact", fact: "", expected: true }),
  },
  {
    kind: "max_ttl",
    label: "Permission lifetime",
    make: () => ({ kind: "max_ttl", max_ttl_secs: 300 }),
  },
];

/** The conditions of one rule. `zone` is the zone the hub reads a time window in (UTC); the fields show and take your local time. */
export function ConditionFields({
  conditions,
  zone,
  onChange,
}: {
  conditions: Condition[];
  zone: string;
  onChange: (next: Condition[]) => void;
}) {
  const set = (i: number, c: Condition) => onChange(conditions.map((x, j) => (j === i ? c : x)));
  const offer = ADD.filter((a) => a.repeat || !conditions.some((c) => c.kind === a.kind));
  return (
    <fieldset className={styles.conditions}>
      <legend>Only when</legend>
      {/* Adding or removing a row glides the space both ways, so neither one jumps. */}
      <Collapse open>
        <div className={styles.conditionRows}>
          {conditions.length === 0 && <p className={styles.soft}>Always, whenever it matches.</p>}
          {conditions.map((c, i) => (
            <div key={i} className={styles.condition}>
              <ConditionRow condition={c} zone={zone} onChange={(n) => set(i, n)} />
              <Button
                variant="link"
                size="small"
                icon="close"
                aria-label="Remove this condition"
                onClick={() => onChange(conditions.filter((_, j) => j !== i))}
              />
            </div>
          ))}
        </div>
      </Collapse>
      <div className={styles.addRow}>
        {offer.map((a) => (
          <Button
            key={a.kind}
            size="small"
            icon="plus"
            onClick={() => onChange([...conditions, a.make()])}
          >
            {a.label}
          </Button>
        ))}
      </div>
    </fieldset>
  );
}

/** One condition's fields, as a phrase with blanks. */
function ConditionRow({
  condition: c,
  zone,
  onChange,
}: {
  condition: Condition;
  zone: string;
  onChange: (next: Condition) => void;
}) {
  const id = useId();
  const view = browserZone();
  // Windows are stored in the hub's zone; only UTC can be shifted, anything else shows as stored.
  const local = zone === "UTC";
  const shown = (t: string) => (local ? utcClockToLocal(t, view) : t);
  const stored = (t: string) => (local && t ? localClockToUtc(t, view) : t);
  const num = (v: string) => (v === "" ? 0 : Math.max(0, Math.round(Number(v))));
  switch (c.kind) {
    case "time_window":
      return (
        <div className={styles.phrase}>
          <label htmlFor={`${id}-a`}>Between</label>
          <input
            id={`${id}-a`}
            type="time"
            value={shown(c.start)}
            onChange={(e) => onChange({ ...c, start: stored(e.target.value) })}
          />
          <label htmlFor={`${id}-b`}>and</label>
          <input
            id={`${id}-b`}
            type="time"
            value={shown(c.end)}
            onChange={(e) => onChange({ ...c, end: stored(e.target.value) })}
          />
          <span className={styles.soft}>
            {local ? `Your time (${view})` : zone}; past midnight wraps.
          </span>
        </div>
      );
    case "max_rate":
      return (
        <div className={styles.phrase}>
          <label htmlFor={`${id}-n`}>At most</label>
          <input
            id={`${id}-n`}
            type="number"
            min={1}
            className={styles.short}
            value={c.max_per_hour}
            onChange={(e) => onChange({ ...c, max_per_hour: num(e.target.value) })}
          />
          <span>an hour</span>
        </div>
      );
    case "arg_constraint":
      return (
        <div className={styles.phrase}>
          <label htmlFor={`${id}-arg`}>When</label>
          <input
            id={`${id}-arg`}
            className={styles.mono}
            placeholder="argument"
            value={c.arg}
            onChange={(e) => onChange({ ...c, arg: e.target.value })}
          />
          <Select
            label="is"
            value={c.op as "int_at_least" | "int_at_most"}
            onChange={(op) => onChange({ ...c, op })}
            options={[
              { value: "int_at_most", label: "at most" },
              { value: "int_at_least", label: "at least" },
            ]}
          />
          <input
            aria-label="Bound"
            type="number"
            className={styles.short}
            value={c.value}
            onChange={(e) => onChange({ ...c, value: Math.round(Number(e.target.value)) })}
          />
        </div>
      );
    case "requires_fact":
      return (
        <div className={styles.phrase}>
          <label htmlFor={`${id}-fact`}>When fact</label>
          <input
            id={`${id}-fact`}
            className={styles.mono}
            placeholder="fact id"
            value={c.fact}
            onChange={(e) => onChange({ ...c, fact: e.target.value })}
          />
          <Select
            label="is known to be"
            value={c.expected ? "true" : "false"}
            onChange={(v) => onChange({ ...c, expected: v === "true" })}
            options={[
              { value: "true", label: "true" },
              { value: "false", label: "false" },
            ]}
          />
        </div>
      );
    case "max_ttl":
      return (
        <div className={styles.phrase}>
          <label htmlFor={`${id}-ttl`}>A permission lasts at most</label>
          <input
            id={`${id}-ttl`}
            type="number"
            min={1}
            className={styles.short}
            value={Math.round(c.max_ttl_secs / 60)}
            onChange={(e) => onChange({ ...c, max_ttl_secs: num(e.target.value) * 60 })}
          />
          <span>min</span>
        </div>
      );
  }
}
