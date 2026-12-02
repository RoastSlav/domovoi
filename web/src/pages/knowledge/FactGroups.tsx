/**
 * Everything Domovoi knows, grouped by host: the host's own facts, then each container's and
 * service's, then the links that touch the host said as sentences. Things the owner named
 * (a bucket, a share) close the list in a group of their own. A withdrawn row folds away where
 * it stood; rows arrive one after another the first time a list draws.
 */
import type { ReactNode } from "react";
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Panel } from "../../ui/kit";
import { FactLine, Sentence, sentenceOf } from "./FactLine";
import { useLeaving, withLeaving } from "./leaving";
import { hostOf, parseSubject, PREDICATES, subjectName, type Names } from "./words";
import styles from "./Knowledge.module.css";

type Fact = Schemas["KnowledgeFactDto"];
type Relation = Schemas["RelationDto"];
type Entity = Schemas["EntityDto"];

const ORDER = Object.keys(PREDICATES);

/** Facts as a person reads a host: the host first, then by name, then by predicate. */
function sorted(facts: Fact[], names: Names): Fact[] {
  return [...facts].sort((a, b) => {
    const ha = parseSubject(a.subject).kind === "host" ? 0 : 1;
    const hb = parseSubject(b.subject).kind === "host" ? 0 : 1;
    return (
      ha - hb ||
      subjectName(a.subject, names).localeCompare(subjectName(b.subject, names)) ||
      ORDER.indexOf(a.predicate) - ORDER.indexOf(b.predicate) ||
      a.id.localeCompare(b.id)
    );
  });
}

/** Links in reading order, so a row folding away keeps its place. */
function sortedLinks(relations: Relation[], names: Names): Relation[] {
  const said = (r: Relation) => sentenceOf(r, names).join(" ");
  return [...relations].sort((a, b) => said(a).localeCompare(said(b)) || a.id.localeCompare(b.id));
}

/** Which host a relation is read under: its first end's host, else its second's. */
export function relationHost(r: Relation): string | null {
  return (r.from && hostOf(r.from)) || (r.to && hostOf(r.to)) || null;
}

/** One group: a head, its facts, its links. */
function Group({
  head,
  facts,
  relations,
  names,
  goingFacts,
  goingLinks,
}: {
  head: ReactNode;
  facts: Fact[];
  relations: Relation[];
  names: Names;
  goingFacts: ReadonlyMap<string, Fact>;
  goingLinks: ReadonlyMap<string, Relation>;
}) {
  return (
    <section className={styles.group}>
      <header className={styles.groupHead}>{head}</header>
      {facts.length > 0 && (
        <ul className={`${styles.lines} stagger`}>
          {sorted(facts, names).map((f) => (
            <FactLine
              key={f.id}
              fact={f}
              names={names}
              showSubject={parseSubject(f.subject).kind !== "host"}
              leaving={goingFacts.has(f.id)}
            />
          ))}
        </ul>
      )}
      {relations.length > 0 && (
        <>
          <p className={styles.subhead}>Links</p>
          <ul className={`${styles.lines} stagger`}>
            {sortedLinks(relations, names).map((r) => (
              <Sentence key={r.id} relation={r} names={names} leaving={goingLinks.has(r.id)} />
            ))}
          </ul>
        </>
      )}
    </section>
  );
}

/** All groups in one panel: hosts in the given order, then named things. */
export function FactGroups({
  hosts,
  facts: given,
  relations: givenLinks,
  entities,
  names,
}: {
  hosts: Schemas["HostDto"][];
  facts: Fact[];
  relations: Relation[];
  entities: Entity[];
  names: Names;
}) {
  const goingFacts = useLeaving<Fact>("facts");
  const goingLinks = useLeaving<Relation>("links");
  const facts = withLeaving(given, goingFacts);
  const relations = withLeaving(givenLinks, goingLinks);
  const loose = facts.filter((f) => !hostOf(f.subject));
  const looseLinks = relations.filter((r) => !relationHost(r));
  const going = { names, goingFacts, goingLinks };
  return (
    <Panel className={styles.groups}>
      {hosts.map((h) => {
        const mine = facts.filter((f) => hostOf(f.subject) === h.id);
        const links = relations.filter((r) => relationHost(r) === h.id);
        if (mine.length === 0 && links.length === 0) return null;
        return (
          <Group
            key={h.id}
            facts={mine}
            relations={links}
            {...going}
            head={
              <>
                <Link className={styles.groupName} to={`/hosts/${h.name}?tab=knowledge`}>
                  <Icon name="hosts" />
                  {h.name}
                </Link>
                <span className={styles.soft}>
                  {mine.length} {mine.length === 1 ? "fact" : "facts"}
                </span>
              </>
            }
          />
        );
      })}
      {(entities.length > 0 || loose.length > 0 || looseLinks.length > 0) && (
        <Group
          facts={loose}
          relations={looseLinks}
          {...going}
          head={
            <>
              <span className={styles.groupName}>
                <Icon name="knowledge" />
                Named things
              </span>
              <span className={styles.soft}>
                {entities.map((e) => `${e.name} (${e.kind})`).join(", ") || "none yet"}
              </span>
            </>
          }
        />
      )}
    </Panel>
  );
}
