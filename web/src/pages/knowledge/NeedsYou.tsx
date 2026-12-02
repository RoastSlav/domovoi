/**
 * What needs the owner on the Facts tab: disputes to settle, proposals to make their own or turn
 * down, and their own facts due a re-check, in that order, each decided where it stands. The
 * section glides shut once nothing is left, and says what the last decision did.
 */
import { useState } from "react";
import type { Schemas } from "../../api/client";
import { Panel, SectionHeading } from "../../ui/kit";
import { Result } from "../incidents/Result";
import { useLeaving, withLeaving } from "./leaving";
import { NeedItem, type Done } from "./NeedItem";
import { askOf, type Ask } from "./tone";
import type { Names } from "./words";
import styles from "./Knowledge.module.css";

type Fact = Schemas["KnowledgeFactDto"];

type Item = { ask: Ask; facts: [Fact, ...Fact[]] };

/** Groups the facts that need the owner: one item per dispute, one per other fact. */
export function needsItems(facts: Fact[]): Item[] {
  const disputes = new Map<string, [Fact, ...Fact[]]>();
  const rest: Item[] = [];
  for (const fact of facts) {
    const ask = askOf(fact);
    if (ask === "disputed") {
      const key = `${fact.subject}|${fact.predicate}`;
      const seen = disputes.get(key);
      if (seen) seen.push(fact);
      else disputes.set(key, [fact]);
    } else if (ask) rest.push({ ask, facts: [fact] });
  }
  const order: Ask[] = ["proposed", "stale"];
  rest.sort(
    (a, b) =>
      order.indexOf(a.ask) - order.indexOf(b.ask) || a.facts[0].id.localeCompare(b.facts[0].id),
  );
  return [...[...disputes.values()].map((f) => ({ ask: "disputed" as const, facts: f })), ...rest];
}

const SAID: Record<Done, string> = {
  accept: "Now yours.",
  verify: "Checked: still true.",
  retract: "Withdrawn.",
};

/** The section; it glides shut when nothing needs the owner. */
export function NeedsYou({ facts, names }: { facts: Fact[]; names: Names }) {
  const going = useLeaving<Fact>("needs");
  const [done, setDone] = useState<Done | null>(null);
  // A decided item keeps its old self while it folds, even after the list reloads without it.
  const items = needsItems(withLeaving(facts, going));
  const open = items.length > 0;
  // The last items drawn, kept folded while the section glides shut.
  const [shown, setShown] = useState(items);
  const ids = (list: Item[]) =>
    list.map((i) => `${i.ask}:${i.facts.map((f) => f.id).join()}`).join("|");
  if (open && ids(shown) !== ids(items)) setShown(items);

  return (
    <>
      {/* Not a Collapse: that clips while open, which would cut off the confirms hanging here. */}
      {shown.length > 0 && (
        <div className={styles.foldRow} data-leaving={!open || undefined} inert={!open}>
          <section
            className={`${styles.fold} ${styles.section} ${styles.opening}`}
            aria-labelledby="needs-title"
          >
            <SectionHeading id="needs-title" note="Domovoi acts on your facts; settle these first">
              Needs you
            </SectionHeading>
            <Panel level={2} as="ul" className={`${styles.needs} ${styles.lines} stagger`}>
              {(open ? items : shown).map(({ ask, facts: group }) => (
                <NeedItem
                  key={group[0].id}
                  ask={ask}
                  facts={group}
                  names={names}
                  leaving={!open || going.has(group[0].id)}
                  onDone={setDone}
                />
              ))}
            </Panel>
          </section>
        </div>
      )}
      <div className={styles.openings}>
        <Result
          of={{ isSuccess: done !== null, isError: false, error: null }}
          success={done ? SAID[done] : ""}
        />
      </div>
    </>
  );
}
