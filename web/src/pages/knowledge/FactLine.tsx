/**
 * One fact as a row (what, value, where it came from, Withdraw) and one link as a sentence
 * ("domovoi backs up to B2 home-hub", Remove). Withdrawing folds the row away in place; a
 * refusal unfolds it with the hub's reason under it.
 */
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Tag } from "../../ui/kit";
import { Withdraw } from "./FactActions";
import { FoldRow } from "./FoldRow";
import { foldAway } from "./leaving";
import { useKnowledgeCommands } from "./queries";
import { LIVE, rowTone, sourceLook, statusLook } from "./tone";
import {
  hostOf,
  predicateLabel,
  relationVerb,
  subjectKindWord,
  subjectName,
  valueText,
  type Names,
} from "./words";
import styles from "./Knowledge.module.css";

type Fact = Schemas["KnowledgeFactDto"];
type Relation = Schemas["RelationDto"];

/** The row's action: a link where the fact is kept elsewhere, Withdraw while it is live. */
function FactAction({
  fact,
  hostName,
  retract,
}: {
  fact: Fact;
  hostName: string | undefined;
  retract: ReturnType<typeof useKnowledgeCommands>["retract"];
}) {
  const what = predicateLabel(fact.predicate).toLowerCase();
  if (fact.predicate === "host_platform" && hostName) {
    return (
      <Link className={styles.inlineLink} to={`/hosts/${hostName}?tab=profile`}>
        Profile
      </Link>
    );
  }
  if (fact.predicate === "management_path" && hostName) {
    return (
      <Link className={styles.inlineLink} to={`/hosts/${hostName}?tab=safety`}>
        Safety
      </Link>
    );
  }
  if (!LIVE.includes(fact.status)) return null;
  return (
    <Withdraw
      label="Withdraw…"
      quiet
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

/** A fact's row. `showSubject` names the container or service the fact is about. */
export function FactLine({
  fact,
  names,
  showSubject,
  leaving,
}: {
  fact: Fact;
  names: Names;
  showSubject: boolean;
  leaving: boolean;
}) {
  const { retract } = useKnowledgeCommands();
  const source = sourceLook(fact.source);
  const state = statusLook(fact);
  const host = hostOf(fact.subject);
  return (
    <FoldRow leaving={leaving} tone={rowTone(fact)} className={styles.fact} error={retract}>
      <span className={styles.what}>
        <strong>{predicateLabel(fact.predicate)}</strong>
        {showSubject && (
          <small>
            {subjectName(fact.subject, names)} · {subjectKindWord(fact.subject)}
          </small>
        )}
      </span>
      <span className={styles.value}>{valueText(fact.predicate, fact.value, names)}</span>
      <span className={styles.tags}>
        {fact.status !== "current" && (
          <Tag tone={state.tone} icon={state.icon}>
            {state.label}
          </Tag>
        )}
        <Tag tone={source.tone} icon={source.icon} outline>
          {source.label}
        </Tag>
      </span>
      <span className={styles.actions}>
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
    <FoldRow leaving={leaving} tone="soft" className={styles.sentence} error={unlink}>
      <span className={styles.value}>
        <b>{from}</b> {verb} <b>{to}</b>
      </span>
      <span className={styles.actions}>
        <Withdraw
          label="Remove…"
          quiet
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
