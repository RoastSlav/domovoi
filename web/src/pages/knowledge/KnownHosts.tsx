/**
 * Everything Domovoi knows, one row per host, so twenty hosts with years of facts stay one short
 * list: each row says how much is known and how much is weak (inferred, old or disputed), and
 * hosts with something weak come first. A row opens into the host's own facts, then each
 * container's and service's, then the links that touch it, said as sentences. Things the owner
 * named close the list. Searching opens every host that matches.
 */
import { useState } from "react";
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Icon, type IconName } from "../../ui/icons";
import { Panel, RowButton, Tag } from "../../ui/kit";
import { StitchedTile } from "../../ui/Stitch";
import { FactLine, Sentence, sentenceOf } from "./FactLine";
import { useLeaving, withLeaving } from "./leaving";
import { trustOf } from "./tone";
import {
  hostOf,
  parseSubject,
  PREDICATES,
  subjectKindWord,
  subjectName,
  type Names,
} from "./words";
import styles from "./Knowledge.module.css";
import known from "./Known.module.css";

type Fact = Schemas["KnowledgeFactDto"];
type Relation = Schemas["RelationDto"];
type Entity = Schemas["EntityDto"];

const ORDER = Object.keys(PREDICATES);

/** Which host a relation is read under: its first end's host, else its second's. */
export function relationHost(r: Relation): string | null {
  return (r.from && hostOf(r.from)) || (r.to && hostOf(r.to)) || null;
}

/** One row of the list: a host, or the owner's named things. */
type Group = {
  key: string;
  name: string;
  icon: IconName;
  /** The host's own page, for a host. */
  to: string | null;
  facts: Fact[];
  links: Relation[];
};

/** The facts of one group split by what they are about: the host first, then by name. */
function bySubject(facts: Fact[], names: Names): Array<{ subject: string; facts: Fact[] }> {
  const groups = new Map<string, Fact[]>();
  for (const f of facts) groups.set(f.subject, [...(groups.get(f.subject) ?? []), f]);
  const rank = (s: string) => (parseSubject(s).kind === "host" ? 0 : 1);
  return [...groups.entries()]
    .sort(
      ([a], [b]) => rank(a) - rank(b) || subjectName(a, names).localeCompare(subjectName(b, names)),
    )
    .map(([subject, list]) => ({
      subject,
      facts: list.sort(
        (a, b) =>
          ORDER.indexOf(a.predicate) - ORDER.indexOf(b.predicate) || a.id.localeCompare(b.id),
      ),
    }));
}

/** "11 facts · 2 links". */
function counts(group: Group): string {
  const f = group.facts.length;
  const l = group.links.length;
  return [f && `${f} ${f === 1 ? "fact" : "facts"}`, l && `${l} ${l === 1 ? "link" : "links"}`]
    .filter(Boolean)
    .join(" · ");
}

/** An opened group: its facts by subject, then its links. */
function GroupBody({
  group,
  names,
  goingFacts,
  goingLinks,
}: {
  group: Group;
  names: Names;
  goingFacts: ReadonlyMap<string, Fact>;
  goingLinks: ReadonlyMap<string, Relation>;
}) {
  const said = (r: Relation) => sentenceOf(r, names).join(" ");
  const links = [...group.links].sort(
    (a, b) => said(a).localeCompare(said(b)) || a.id.localeCompare(b.id),
  );
  return (
    <div className={known.body}>
      {bySubject(group.facts, names).map(({ subject, facts }) => {
        const kind = parseSubject(subject).kind;
        return (
          <section key={subject} className={known.subject}>
            <h3 className={known.subjectHead}>
              {kind === "host" ? (
                "This host"
              ) : (
                <>
                  {subjectName(subject, names)}
                  <small>{subjectKindWord(subject)}</small>
                </>
              )}
            </h3>
            <ul className={`${styles.lines} stagger`}>
              {facts.map((f) => (
                <FactLine key={f.id} fact={f} names={names} leaving={goingFacts.has(f.id)} />
              ))}
            </ul>
          </section>
        );
      })}
      {links.length > 0 && (
        <section className={known.subject}>
          <h3 className={known.subjectHead}>Links</h3>
          <ul className={`${styles.lines} stagger`}>
            {links.map((r) => (
              <Sentence key={r.id} relation={r} names={names} leaving={goingLinks.has(r.id)} />
            ))}
          </ul>
        </section>
      )}
      {group.to && (
        <Link className={known.openHost} to={group.to}>
          Open {group.name}&rsquo;s page
          <Icon name="chevron" />
        </Link>
      )}
    </div>
  );
}

/**
 * The list. `hosts` are the hosts to show (one, on a host's page or with a host chosen, which
 * shows its facts with no row to open); `expandAll` opens every row (a search).
 */
export function KnownHosts({
  hosts,
  facts: given,
  relations: givenLinks,
  entities,
  names,
  expandAll = false,
}: {
  hosts: Schemas["HostDto"][];
  facts: Fact[];
  relations: Relation[];
  entities: Entity[];
  names: Names;
  expandAll?: boolean;
}) {
  const goingFacts = useLeaving<Fact>("facts");
  const goingLinks = useLeaving<Relation>("links");
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const facts = withLeaving(given, goingFacts);
  const relations = withLeaving(givenLinks, goingLinks);
  const going = { names, goingFacts, goingLinks };

  const weak = (g: Group) => g.facts.filter((f) => trustOf(f).level === 1).length;
  const groups: Group[] = hosts
    .map((h) => ({
      key: h.id,
      name: h.name,
      icon: names.icons.get(h.id) ?? ("hosts" as IconName),
      to: `/hosts/${h.name}?tab=knowledge`,
      facts: facts.filter((f) => hostOf(f.subject) === h.id),
      links: relations.filter((r) => relationHost(r) === h.id),
    }))
    .filter((g) => g.facts.length > 0 || g.links.length > 0)
    .sort((a, b) => Number(weak(b) > 0) - Number(weak(a) > 0) || a.name.localeCompare(b.name));
  const loose = facts.filter((f) => !hostOf(f.subject));
  const looseLinks = relations.filter((r) => !relationHost(r));
  if (entities.length > 0 || loose.length > 0 || looseLinks.length > 0) {
    groups.push({
      key: "named",
      name: "Named things",
      icon: "knowledge",
      to: null,
      facts: loose,
      links: looseLinks,
    });
  }

  if (hosts.length === 1 && groups.length === 1 && groups[0]) {
    return (
      <Panel className={known.single}>
        <GroupBody group={groups[0]} {...going} />
      </Panel>
    );
  }

  const toggle = (key: string) => {
    const next = new Set(open);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    setOpen(next);
  };
  return (
    <Panel as="ul" className={known.list}>
      {groups.map((g) => {
        const isOpen = expandAll || open.has(g.key);
        const toCheck = weak(g);
        const bodyId = `known-${g.key}`;
        return (
          <li key={g.key} className={known.item} data-open={isOpen || undefined}>
            <RowButton
              className={known.head}
              aria-expanded={isOpen}
              aria-controls={bodyId}
              aria-label={`${g.name}: ${counts(g)}${toCheck > 0 ? `, ${toCheck} weak` : ""}`}
              onClick={() => toggle(g.key)}
            >
              <Icon name="chevron" className={known.chevron} />
              <StitchedTile
                tone={toCheck > 0 ? "ochre" : "sage"}
                label={toCheck > 0 ? "Some of it is weak" : "Well known"}
              >
                <Icon name={g.icon} size={20} />
              </StitchedTile>
              <span className={known.name}>{g.name}</span>
              <span className={known.counts}>{counts(g)}</span>
              {toCheck > 0 && (
                <Tag tone="ochre" icon="question">
                  {toCheck} weak
                </Tag>
              )}
            </RowButton>
            <div id={bodyId}>
              <Collapse open={isOpen}>
                <GroupBody group={g} {...going} />
              </Collapse>
            </div>
          </li>
        );
      })}
    </Panel>
  );
}
