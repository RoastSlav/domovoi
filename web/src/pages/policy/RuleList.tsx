/**
 * Rules grouped under the host they apply to (all hosts first), each a sentence. Used for the
 * active version, the draft and every published version, so a rule reads the same everywhere.
 */
import type { ReactNode } from "react";
import { Icon } from "../../ui/icons";
import { Panel } from "../../ui/kit";
import { StitchedTile } from "../../ui/Stitch";
import type { Schemas } from "../../api/client";
import { hostIcon } from "../hosts/tone";
import type { Rule } from "./queries";
import { actsAlone, RuleColumns, RuleLine, type Mark } from "./RuleLine";
import { groupByHost, type Names } from "./words";
import styles from "./Policy.module.css";

type Host = Schemas["HostDto"];

/** The grouped rules. `actions` draws a rule's row actions; `marks` says what a draft changed. */
export function RuleList({
  rules,
  names,
  hosts,
  zone,
  label,
  marks,
  suspended,
  actions,
  footer,
}: {
  rules: readonly Rule[];
  names: Names;
  hosts: readonly Host[];
  zone: string;
  /** What the list is, for assistive technology ("Rules in version 3"). */
  label: string;
  marks?: ReadonlyMap<string, Mark>;
  suspended?: ReadonlySet<string>;
  actions?: (rule: Rule) => ReactNode;
  /** Something that closes the panel, such as the rules a draft removed. */
  footer?: ReactNode;
}) {
  const groups = groupByHost(rules, names);
  return (
    <Panel as="section" className={styles.groups} aria-label={label}>
      <RuleColumns actions={Boolean(actions)} />
      {groups.map((group) => {
        const host = hosts.find((h) => h.id === group.hostId);
        const allow = group.rules.filter(actsAlone).length;
        return (
          <section key={group.key} className={styles.group} aria-label={group.name}>
            <header className={styles.groupHead}>
              <StitchedTile tone="soft" label={group.name}>
                <Icon
                  name={host ? hostIcon(host) : group.hostId ? "question" : "hosts"}
                  size={18}
                />
              </StitchedTile>
              <strong>{group.name}</strong>
              <span className={styles.meta}>
                {group.rules.length} {group.rules.length === 1 ? "rule" : "rules"}
                {allow > 0 &&
                  ` · ${allow} ${allow === 1 ? "acts" : "act"} on ${allow === 1 ? "its" : "their"} own`}
              </span>
            </header>
            <ul className={styles.lines}>
              {group.rules.map((rule) => (
                <li key={rule.id} className={styles.rise}>
                  <RuleLine
                    rule={rule}
                    names={names}
                    zone={zone}
                    mark={marks?.get(rule.id)}
                    suspended={suspended?.has(rule.id)}
                    actions={actions?.(rule)}
                  />
                </li>
              ))}
            </ul>
          </section>
        );
      })}
      {footer}
    </Panel>
  );
}
