/**
 * One fact as a row (what, value, how far it can be trusted, History and Withdraw) and one link as
 * a sentence ("domovoi backs up to B2 home-hub", Remove). History opens under the row with what
 * the fact replaced; withdrawing folds the row away in place, and a refusal unfolds it with the
 * hub's reason under it.
 */
import { useState } from "react";
import { useNavigate } from "react-router";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Button } from "../../ui/kit";
import { LoadError } from "../../ui/states";
import { Time } from "../incidents/Time";
import { Withdraw } from "./FactActions";
import { FoldRow } from "./FoldRow";
import { foldAway } from "./leaving";
import { useFactHistory, useKnowledgeCommands } from "./queries";
import { LIVE, rowTone, sourceLook, statusLook } from "./tone";
import { TrustMeter } from "./TrustMeter";
import { hostOf, predicateLabel, relationVerb, subjectName, valueText, type Names } from "./words";
import styles from "./Knowledge.module.css";
import known from "./Known.module.css";

type Fact = Schemas["KnowledgeFactDto"];
type Relation = Schemas["RelationDto"];

/** The row's own action: where the fact is kept elsewhere, a way there; else Withdraw. */
function FactAction({
  fact,
  hostName,
  retract,
}: {
  fact: Fact;
  hostName: string | undefined;
  retract: ReturnType<typeof useKnowledgeCommands>["retract"];
}) {
  const navigate = useNavigate();
  const what = predicateLabel(fact.predicate).toLowerCase();
  const elsewhere =
    fact.predicate === "host_platform"
      ? { label: "Profile", tab: "profile" }
      : fact.predicate === "management_path"
        ? { label: "Safety", tab: "safety" }
        : null;
  if (elsewhere && hostName) {
    return (
      <Button
        size="small"
        icon="chevron"
        onClick={() => void navigate(`/hosts/${hostName}?tab=${elsewhere.tab}`)}
      >
        {elsewhere.label}
      </Button>
    );
  }
  if (!LIVE.includes(fact.status)) return null;
  return (
    <Withdraw
      label="Withdraw…"
      icon="close"
      small
      question={`Withdraw this ${what}?`}
      why="Domovoi stops relying on it. Its history stays."
      confirm="Withdraw"
      onConfirm={() =>
        void foldAway("facts", fact, () =>
          retract.mutateAsync({ id: fact.id, version: fact.version }),
        ).catch(() => undefined)
      }
    />
  );
}

/** What a fact replaced or was withdrawn from, newest first. */
function FactHistory({ fact, names, open }: { fact: Fact; names: Names; open: boolean }) {
  const history = useFactHistory(fact.subject, fact.predicate, open);
  if (history.isPending) return <p className={known.history}>Reading its history…</p>;
  if (history.isError) {
    return <LoadError error={history.error} onRetry={() => void history.refetch()} />;
  }
  const earlier = history.data.filter((f) => f.id !== fact.id);
  if (earlier.length === 0) {
    return <p className={known.history}>Nothing earlier: this is the first thing said about it.</p>;
  }
  return (
    <ol className={known.history}>
      {earlier.map((f) => (
        <li key={f.id}>
          <span>{valueText(f.predicate, f.value, names)}</span>
          <small>
            {statusLook(f).label} · {sourceLook(f.source).label} ·{" "}
            <Time at={f.retracted_at ?? f.observed_at} />
          </small>
        </li>
      ))}
    </ol>
  );
}

/** A fact's row. `label` overrides the predicate's name (a container's fact names it). */
export function FactLine({ fact, names, leaving }: { fact: Fact; names: Names; leaving: boolean }) {
  const { retract } = useKnowledgeCommands();
  const [history, setHistory] = useState(false);
  const host = hostOf(fact.subject);
  return (
    <FoldRow
      leaving={leaving}
      tone={rowTone(fact)}
      className={known.fact}
      error={retract}
      below={
        <Collapse open={history}>
          <FactHistory fact={fact} names={names} open={history} />
        </Collapse>
      }
    >
      <span className={known.label}>{predicateLabel(fact.predicate)}</span>
      <span className={styles.value}>{valueText(fact.predicate, fact.value, names)}</span>
      <TrustMeter fact={fact} />
      <span className={known.rowActions}>
        <Button
          size="small"
          icon="clock"
          aria-expanded={history}
          onClick={() => setHistory(!history)}
        >
          History
        </Button>
        <FactAction
          fact={fact}
          hostName={host ? names.hosts.get(host) : undefined}
          retract={retract}
        />
      </span>
    </FoldRow>
  );
}

/** "from verb to", with each end named. */
export function sentenceOf(relation: Relation, names: Names): [string, string, string] {
  return [
    relation.from ? subjectName(relation.from, names) : "something removed",
    relationVerb(relation.kind),
    relation.to ? subjectName(relation.to, names) : "something removed",
  ];
}

/** A link's row. */
export function Sentence({
  relation,
  names,
  leaving,
}: {
  relation: Relation;
  names: Names;
  leaving: boolean;
}) {
  const { unlink } = useKnowledgeCommands();
  const [from, verb, to] = sentenceOf(relation, names);
  return (
    <FoldRow leaving={leaving} tone="soft" className={known.sentence} error={unlink}>
      <span className={styles.value}>
        <b>{from}</b> {verb} <b>{to}</b>
      </span>
      <span className={known.rowActions}>
        <Withdraw
          label="Remove…"
          icon="close"
          small
          question={`Remove “${from} ${verb} ${to}”?`}
          why="Investigations stop following this link."
          confirm="Remove"
          onConfirm={() =>
            void foldAway("links", relation, () =>
              unlink.mutateAsync({ id: relation.id, version: relation.version }),
            ).catch(() => undefined)
          }
        />
      </span>
    </FoldRow>
  );
}
