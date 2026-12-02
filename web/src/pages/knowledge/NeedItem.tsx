/**
 * One thing that needs the owner: a dispute (keep one value), a proposal (make it theirs or turn
 * it down) or their own fact due a re-check (still true, or no longer). Its tag leads its line,
 * the decisions sit at its right end, and once decided it folds away; a refusal unfolds it with
 * the hub's reason under it.
 */
import { Link } from "react-router";
import { api, unwrap, type Schemas } from "../../api/client";
import { Tag } from "../../ui/kit";
import { Time } from "../incidents/Time";
import { FactDecision, Withdraw } from "./FactActions";
import { FoldRow } from "./FoldRow";
import { foldAway } from "./leaving";
import { useKnowledgeCommands } from "./queries";
import { askLook, isOwners, sourceLook, type Ask } from "./tone";
import {
  hostOf,
  needsPassword,
  predicateLabel,
  subjectKindWord,
  subjectName,
  valueText,
  type Names,
} from "./words";
import styles from "./Knowledge.module.css";

type Fact = Schemas["KnowledgeFactDto"];

/** What the panel says after a decision lands. */
export type Done = "accept" | "verify" | "retract";

/** A fact's evidence as a link, when it points at something the app shows. */
function Evidence({ of }: { of: string | null | undefined }) {
  if (!of) return null;
  const [kind, id] = of.split(":");
  const base = { operation: "/operations/", incident: "/incidents/", note: "/knowledge/notes/" };
  const to = kind && kind in base ? `${base[kind as keyof typeof base]}${id}` : null;
  if (!to) return null;
  return (
    <>
      {" · "}
      <Link className={styles.inlineLink} to={to}>
        from this {kind}
      </Link>
    </>
  );
}

/** "immich-postgres (container on domovoi)", or just the host's name. */
function Who({ fact, names }: { fact: Fact; names: Names }) {
  const host = hostOf(fact.subject);
  const kind = subjectKindWord(fact.subject);
  return (
    <>
      <b>{subjectName(fact.subject, names)}</b>
      {kind !== "host" && (
        <span className={styles.soft}>
          {" "}
          ({kind}
          {host && kind !== "named thing" ? ` on ${names.hosts.get(host) ?? "a removed host"}` : ""}
          )
        </span>
      )}
    </>
  );
}

/** The item. `onDone` tells the panel which decision landed. */
export function NeedItem({
  ask,
  facts,
  names,
  leaving,
  onDone,
}: {
  ask: Ask;
  facts: [Fact, ...Fact[]];
  names: Names;
  leaving: boolean;
  onDone: (done: Done) => void;
}) {
  const cmd = useKnowledgeCommands();
  const fact = facts[0];
  const look = askLook(ask);
  const pw = needsPassword(fact.predicate);
  const what = predicateLabel(fact.predicate);
  const busy = cmd.accept.isPending || cmd.verify.isPending || cmd.retract.isPending;
  const failed = [cmd.accept, cmd.verify, cmd.retract].find((m) => m.isError) ?? cmd.accept;
  const later = busy ? "Saving…" : undefined;

  // Folds the item away while `run` decides it; a refusal unfolds it (the row shows why).
  const decide = (done: Done, run: () => Promise<unknown>) =>
    void foldAway("needs", fact, run).then(
      () => onDone(done),
      () => undefined,
    );

  // Keeping one side of a dispute withdraws the others, which settles it; a value that is not
  // the owner's is then made theirs, read again first because settling changed its version.
  const keep = (chosen: Fact, password?: string) =>
    decide(isOwners(chosen) ? "retract" : "accept", async () => {
      for (const other of facts.filter((f) => f.id !== chosen.id)) {
        await cmd.retract.mutateAsync({ id: other.id, version: other.version });
      }
      if (isOwners(chosen)) return;
      const fresh = await unwrap(
        api.GET("/api/v1/knowledge/facts/{id}", { params: { path: { id: chosen.id } } }),
      );
      await cmd.accept.mutateAsync({
        id: chosen.id,
        body: { expected_version: fresh.version, password },
      });
    });
  const withdraw = () =>
    decide("retract", () => cmd.retract.mutateAsync({ id: fact.id, version: fact.version }));

  return (
    <FoldRow leaving={leaving} tone={look.tone} className={styles.ask} error={failed}>
      <div className={styles.askText}>
        <span className={styles.askTitle}>
          <Tag tone={look.tone} icon={look.icon}>
            {look.label}
          </Tag>
          <span>
            <Who fact={fact} names={names} /> · {what}
            {ask !== "disputed" && <>: {valueText(fact.predicate, fact.value, names)}</>}
          </span>
        </span>
        {ask === "disputed" ? (
          <ul className={styles.choices}>
            {facts.map((f) => (
              <li key={f.id} className={styles.choice}>
                <b>{valueText(f.predicate, f.value, names)}</b>
                <span className={styles.meta}>
                  {sourceLook(f.source).label} · <Time at={f.observed_at} />
                </span>
                <FactDecision
                  label="Keep this"
                  password={pw && !isOwners(f)}
                  question={`Keep ${what.toLowerCase()} as ${valueText(f.predicate, f.value, names)}?`}
                  onConfirm={(p) => keep(f, p)}
                  disabledReason={later}
                />
              </li>
            ))}
          </ul>
        ) : (
          <span className={styles.meta}>
            {ask === "stale" ? (
              <>
                Yours, last checked <Time at={fact.last_verified_at ?? fact.observed_at} />
              </>
            ) : (
              <>
                {sourceLook(fact.source).label} · <Time at={fact.observed_at} />
              </>
            )}
            <Evidence of={fact.evidence} />
          </span>
        )}
      </div>
      {ask !== "disputed" && (
        <div className={styles.actions}>
          <FactDecision
            label={ask === "proposed" ? "Make it mine" : "Still true"}
            icon={ask === "proposed" ? "personCheck" : "check"}
            password={pw}
            question={ask === "proposed" ? `Make “${what}” yours?` : `Is “${what}” still true?`}
            onConfirm={(password) =>
              ask === "proposed"
                ? decide("accept", () =>
                    cmd.accept.mutateAsync({
                      id: fact.id,
                      body: { expected_version: fact.version, password },
                    }),
                  )
                : decide("verify", () =>
                    cmd.verify.mutateAsync({
                      id: fact.id,
                      body: { expected_version: fact.version, password },
                    }),
                  )
            }
            disabledReason={later}
          />
          <Withdraw
            label={ask === "proposed" ? "Not true…" : "No longer true…"}
            question={
              ask === "proposed"
                ? `Turn down this ${what.toLowerCase()}?`
                : `Withdraw this ${what.toLowerCase()}?`
            }
            why={
              ask === "proposed"
                ? "Domovoi stops using it. It may propose it again if it sees it again."
                : "Domovoi stops relying on it. You can state it again at any time."
            }
            confirm={ask === "proposed" ? "Turn it down" : "Withdraw"}
            onConfirm={withdraw}
          />
        </div>
      )}
    </FoldRow>
  );
}
