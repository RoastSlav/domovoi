/**
 * The host's Knowledge tab: what needs the owner about this host, what Domovoi knows about it
 * and its containers and services, its links, and its notes (with the notes for every host).
 * The same rows as the Knowledge page, which shows every host.
 */
import { useState } from "react";
import { Link, useNavigate } from "react-router";
import { Collapse } from "../../ui/Collapse";
import { Button, Panel, SectionHeading } from "../../ui/kit";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { FactGroups, relationHost } from "../knowledge/FactGroups";
import { NeedsYou } from "../knowledge/NeedsYou";
import { newNotePath, NotesTab } from "../knowledge/NotesTab";
import { useEntities, useFacts, useNames, useRelations } from "../knowledge/queries";
import { StateForm } from "../knowledge/StateForm";
import { LIVE } from "../knowledge/tone";
import { Result } from "../incidents/Result";
import { hostOf } from "../knowledge/words";
import { useHostList } from "./queries";
import k from "../knowledge/Knowledge.module.css";

/** The tab. */
export function KnowledgeTab({ name }: { name: string }) {
  const hosts = useHostList();
  const facts = useFacts();
  const relations = useRelations();
  const entities = useEntities();
  const names = useNames();
  const [telling, setTelling] = useState(false);
  const [saved, setSaved] = useState<string | null>(null);
  const navigate = useNavigate();
  const host = hosts.data?.find((h) => h.name === name);

  const loading = [hosts, facts, relations, entities].find((r) => r.isPending);
  if (loading) return <Loading label="Reading what Domovoi knows" delay={300} />;
  const failed = [hosts, facts, relations, entities].find((r) => r.isError);
  if (failed) return <LoadError error={failed.error} onRetry={() => void failed.refetch()} />;
  if (!host || !hosts.data) return null;

  const mine = (facts.data ?? []).filter((f) => hostOf(f.subject) === host.id);
  const links = (relations.data ?? []).filter((r) => relationHost(r) === host.id);

  return (
    <div className={k.swap}>
      <NeedsYou facts={mine.filter((f) => LIVE.includes(f.status))} names={names} />
      <section className={k.section} aria-labelledby="host-known-title">
        <div className={k.sectionBar}>
          <SectionHeading id="host-known-title" note="what investigations read about this host">
            What Domovoi knows
          </SectionHeading>
          <div className={k.actions}>
            <Link className={k.inlineLink} to={`/knowledge?host=${encodeURIComponent(name)}`}>
              Open in Knowledge
            </Link>
            <Button
              variant="primary"
              icon="knowledge"
              aria-expanded={telling}
              onClick={() => setTelling(!telling)}
            >
              Tell Domovoi…
            </Button>
          </div>
        </div>
        <Collapse open={telling}>
          <div className={k.opening}>
            <Panel className={k.card}>
              <StateForm
                hosts={hosts.data}
                entities={entities.data ?? []}
                hostId={host.id}
                onDone={() => setTelling(false)}
                onSaved={setSaved}
              />
            </Panel>
          </div>
        </Collapse>
        <Result
          of={{ isSuccess: saved !== null && !telling, isError: false, error: null }}
          success={saved ?? ""}
        />
        {mine.length === 0 && links.length === 0 ? (
          <Panel>
            <EmptyPanel title="Nothing known yet">
              Say what {name} is for, how important it is and what it needs; investigations read it.
            </EmptyPanel>
          </Panel>
        ) : (
          <FactGroups hosts={[host]} facts={mine} relations={links} entities={[]} names={names} />
        )}
      </section>
      <NotesTab
        hosts={hosts.data}
        host={host}
        q=""
        action={
          <Button icon="note" onClick={() => void navigate(newNotePath(name))}>
            New note
          </Button>
        }
      />
    </div>
  );
}
