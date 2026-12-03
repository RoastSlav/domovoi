/**
 * The rules in force: the active version, grouped by host, each a sentence, with the hub's
 * standing notes on what policy can and cannot do. A rule on hold (its breaker tripped) is marked
 * red. Changing anything happens in the draft.
 */
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Panel, SectionHeading } from "../../ui/kit";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { Time } from "../incidents/Time";
import { useAutonomy, useVersion } from "./queries";
import { RuleList } from "./RuleList";
import { useRuleFromParam } from "./useRuleFromParam";
import { actorWords, type Names } from "./words";
import styles from "./Policy.module.css";

type Overview = Schemas["PolicyOverviewDto"];
type Host = Schemas["HostDto"];

/** The tab. */
export function RulesTab({
  overview,
  names,
  hosts,
}: {
  overview: Overview;
  names: Names;
  hosts: readonly Host[];
}) {
  const active = overview.active ?? null;
  const version = useVersion(active?.number ?? null);
  const autonomy = useAutonomy();
  const suspended = new Set((autonomy.data?.suspended_rules ?? []).map((s) => s.rule));
  useRuleFromParam(Boolean(version.data));

  return (
    <>
      {!active ? (
        <Panel>
          <EmptyPanel title="Nothing published yet">
            Without rules, Domovoi reads freely and asks you before every change. Write rules in a
            draft, then publish them.
          </EmptyPanel>
        </Panel>
      ) : version.isError ? (
        <LoadError error={version.error} onRetry={() => void version.refetch()} />
      ) : !version.data ? (
        <Loading label="Loading the rules" delay={300} />
      ) : (
        <>
          <SectionHeading
            id="rules-title"
            note={
              <>
                published <Time at={active.published_at} /> by {actorWords(active.published_by)} ·{" "}
                {active.rule_count} {active.rule_count === 1 ? "rule" : "rules"}
                {active.locked_count > 0 && `, ${active.locked_count} locked`}
              </>
            }
          >
            Version {active.number} is in force
          </SectionHeading>
          {version.data.rules.length === 0 ? (
            <Panel>
              <EmptyPanel title="No rules in this version">
                Reading is allowed and every change asks you.
              </EmptyPanel>
            </Panel>
          ) : (
            <RuleList
              label={`Rules in version ${active.number}`}
              rules={version.data.rules}
              names={names}
              hosts={hosts}
              zone={overview.time_window_zone}
              suspended={suspended}
            />
          )}
        </>
      )}
      {overview.notes.length > 0 && (
        <section className={styles.notes} aria-labelledby="notes-title">
          <SectionHeading id="notes-title" note="what the hub does with these rules">
            Good to know
          </SectionHeading>
          {overview.notes.map((note) => (
            <p key={note}>
              <Icon name="info" size={14} />
              {note}
            </p>
          ))}
        </section>
      )}
    </>
  );
}
