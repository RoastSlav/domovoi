/**
 * Relations Domovoi proposed: while linking one incident to its cause, or from what Docker
 * records about a host's containers. Made the owner's, a dependency links incidents about its
 * two ends from then on, with no model; turned down, it is not proposed again.
 */
import type { Schemas } from "../../api/client";
import { Button, Panel, SectionHeading, Tag } from "../../ui/kit";
import { Result } from "../incidents/Result";
import { useKnowledgeCommands } from "./queries";
import { relationVerb, subjectName, type Names } from "./words";
import { askLook } from "./tone";
import styles from "./Knowledge.module.css";
import needs from "./Needs.module.css";

type Relation = Schemas["RelationDto"];

const LIVE = ["current", "stale"];

/** The relation kinds that link incidents once the owner confirms them. */
const LINKS_INCIDENTS = ["depends_on", "runs_on", "stores_on"];

/** Whether `relation` waits on the owner: proposed by Domovoi and still live. */
export function proposedRelation(relation: Relation): boolean {
  return relation.source === "inferred" && LIVE.includes(relation.status);
}

/** The section, or nothing when no relation waits on the owner. */
export function ProposedRelations({ relations, names }: { relations: Relation[]; names: Names }) {
  const { adoptRelation, unlink } = useKnowledgeCommands();
  const waiting = relations.filter(proposedRelation);
  const look = askLook("proposed");
  const busy = adoptRelation.isPending || unlink.isPending ? "Saving…" : undefined;
  if (waiting.length === 0) {
    return (
      <div className={styles.openings}>
        <Result of={adoptRelation} success="Now yours: it links incidents from now on." />
        <Result of={unlink} success="Turned down: it is not proposed again." />
      </div>
    );
  }

  return (
    <section className={styles.section} aria-labelledby="proposed-relations-title">
      <SectionHeading
        id="proposed-relations-title"
        note="proposed from your hosts and from linked incidents"
      >
        How your setup fits together
      </SectionHeading>
      <Panel level={2} as="ul" className={`${styles.needs} ${styles.lines}`}>
        {waiting.map((r) => {
          const said = `${r.from ? subjectName(r.from, names) : "?"} ${relationVerb(r.kind)} ${r.to ? subjectName(r.to, names) : "?"}`;
          return (
            <li key={r.id} aria-label={said} className={`${needs.item} ${needs.relation}`}>
              <span className={needs.kind}>
                <Tag tone={look.tone} icon={look.icon}>
                  {look.label}
                </Tag>
              </span>
              <p className={needs.subject}>{said}</p>
              <p className={`${needs.claim} ${styles.soft}`}>
                {LINKS_INCIDENTS.includes(r.kind)
                  ? "Once yours, it links incidents about these two without asking the model."
                  : "Once yours, it is part of what Domovoi knows about your setup."}
              </p>
              <div className={needs.decide}>
                <Button
                  variant="primary"
                  icon="ok"
                  onClick={() => adoptRelation.mutate(r.id)}
                  disabledReason={busy}
                >
                  It does
                </Button>
                <Button
                  onClick={() => unlink.mutate({ id: r.id, version: r.version })}
                  disabledReason={busy}
                >
                  It does not
                </Button>
              </div>
            </li>
          );
        })}
      </Panel>
      <div className={styles.openings}>
        <Result of={adoptRelation} success="Now yours: it links incidents from now on." />
        <Result of={unlink} success="Turned down: it is not proposed again." />
      </div>
    </section>
  );
}
