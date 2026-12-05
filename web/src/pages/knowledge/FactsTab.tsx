/**
 * The Facts tab: what needs the owner first, then everything Domovoi knows grouped by host. The
 * page's host and words narrow both; this tab adds where a fact came from. What a fact replaced
 * opens under the fact itself (History), so years of changes never crowd the list.
 */
import type { Schemas } from "../../api/client";
import { Select } from "../../ui/fields";
import { SectionHeading } from "../../ui/kit";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { KnownHosts, relationHost } from "./KnownHosts";
import { NeedsYou } from "./NeedsYou";
import { ProposedRelations } from "./ProposedRelations";
import { useEntities, useFacts, useNames, useRelations } from "./queries";
import { isOwners, LIVE } from "./tone";
import { hostOf, relationVerb, subjectName } from "./words";
import list from "../../ui/listPage.module.css";
import styles from "./Knowledge.module.css";

type Fact = Schemas["KnowledgeFactDto"];

/** Where a fact came from, as the filter groups it. */
export type SourceFilter = "" | "mine" | "domovoi" | "integration";

function fromSource(fact: Fact, source: SourceFilter): boolean {
  if (source === "mine") return isOwners(fact);
  if (source === "domovoi") return fact.source === "discovered" || fact.source === "inferred";
  if (source === "integration") return fact.source === "integration";
  return true;
}

/** The tab. `host` narrows to one host (null: every host); `q` searches the facts' words. */
export function FactsTab({
  hosts,
  host,
  q,
  source,
  onSource,
}: {
  hosts: Schemas["HostDto"][];
  host: Schemas["HostDto"] | null;
  q: string;
  source: SourceFilter;
  onSource: (s: SourceFilter) => void;
}) {
  const facts = useFacts({ q });
  const relations = useRelations();
  const entities = useEntities();
  const names = useNames();

  if (facts.isPending || relations.isPending || entities.isPending) {
    return <Loading label="Reading what Domovoi knows" delay={300} />;
  }
  const failed = [facts, relations, entities].find((r) => r.isError);
  if (failed) return <LoadError error={failed.error} onRetry={() => void failed.refetch()} />;

  const here = (facts.data ?? []).filter((f) => !host || hostOf(f.subject) === host.id);
  const shown = here.filter((f) => fromSource(f, source));
  const words = q.trim().toLowerCase();
  const links = (relations.data ?? []).filter((r) => {
    if (host && relationHost(r) !== host.id) return false;
    if (!words) return true;
    const said = `${r.from ? subjectName(r.from, names) : ""} ${relationVerb(r.kind)} ${r.to ? subjectName(r.to, names) : ""}`;
    return said.toLowerCase().includes(words);
  });

  return (
    <>
      <NeedsYou facts={here.filter((f) => LIVE.includes(f.status))} names={names} />
      <ProposedRelations
        relations={(relations.data ?? []).filter((r) => !host || relationHost(r) === host.id)}
        names={names}
      />
      <section className={styles.section} aria-labelledby="known-title">
        <div className={styles.sectionBar}>
          <SectionHeading id="known-title" note="what investigations and the Operator read">
            What Domovoi knows
          </SectionHeading>
          <div className={list.filters}>
            <Select
              label="From"
              value={source}
              onChange={onSource}
              options={[
                { value: "", label: "Anyone" },
                { value: "mine", label: "You" },
                { value: "domovoi", label: "Domovoi" },
                { value: "integration", label: "Integrations" },
              ]}
            />
          </div>
        </div>
        {shown.length === 0 && links.length === 0 ? (
          <EmptyPanel title={words || source || host ? "Nothing matches" : "Nothing known yet"}>
            {words || source || host
              ? "Try other words, or every host and source."
              : "Tell Domovoi what each host is for and what it needs; investigations read it."}
          </EmptyPanel>
        ) : (
          <KnownHosts
            hosts={host ? [host] : hosts}
            expandAll={Boolean(words)}
            facts={shown}
            relations={source && source !== "mine" ? [] : links}
            entities={host ? [] : (entities.data ?? [])}
            names={names}
          />
        )}
      </section>
    </>
  );
}
