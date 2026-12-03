/**
 * Every published version, newest first, one row each. A row opens into what changed from the
 * version before it (or all its rules), and the review findings the owner acknowledged when it
 * went out, with who and when.
 */
import { useState } from "react";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Segmented } from "../../ui/fields";
import { Icon } from "../../ui/icons";
import { Panel, RowButton, SectionHeading, Tag } from "../../ui/kit";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { StitchedTile } from "../../ui/Stitch";
import { absolute, Time } from "../incidents/Time";
import { useVersion, useVersions } from "./queries";
import { RuleColumns, RuleLine } from "./RuleLine";
import { RuleList } from "./RuleList";
import { findingWord } from "./tone";
import { actorWords, diffRules, type Names } from "./words";
import styles from "./Policy.module.css";

type Overview = Schemas["PolicyOverviewDto"];
type Host = Schemas["HostDto"];
type Summary = Schemas["VersionSummaryDto"];

/** The tab. */
export function HistoryTab({
  overview,
  names,
  hosts,
}: {
  overview: Overview;
  names: Names;
  hosts: readonly Host[];
}) {
  const versions = useVersions();
  const [open, setOpen] = useState<number | null>(null);
  if (versions.isError)
    return <LoadError error={versions.error} onRetry={() => void versions.refetch()} />;
  if (!versions.data) return <Loading label="Loading versions" delay={300} />;
  if (versions.data.length === 0)
    return (
      <Panel>
        <EmptyPanel title="Nothing published yet">
          Each time you publish a draft it becomes a version here, with what changed.
        </EmptyPanel>
      </Panel>
    );

  return (
    <section className={styles.section} aria-labelledby="history-title">
      <SectionHeading id="history-title" note="newest first; open one to see what changed">
        Published versions
      </SectionHeading>
      <Panel as="ul" className={styles.versions} aria-label="Published versions">
        {versions.data.map((v) => {
          const isOpen = open === v.number;
          return (
            <li key={v.number} className={styles.version}>
              <RowButton
                className={styles.versionRow}
                aria-expanded={isOpen}
                onClick={() => setOpen(isOpen ? null : v.number)}
              >
                <StitchedTile
                  tone={v.number === overview.active?.number ? "sage" : "soft"}
                  label={`Version ${v.number}`}
                >
                  <span className={styles.tileNumber}>{v.number}</span>
                </StitchedTile>
                <span className={styles.what}>
                  <strong>Version {v.number}</strong>
                  <small>
                    <Time at={v.published_at} exact /> by {actorWords(v.published_by)} ·{" "}
                    {v.rule_count} {v.rule_count === 1 ? "rule" : "rules"}
                    {v.locked_count > 0 && `, ${v.locked_count} locked`}
                  </small>
                </span>
                <span className={styles.tags}>
                  {v.number === overview.active?.number && (
                    <Tag tone="sage" icon="ok">
                      In force
                    </Tag>
                  )}
                </span>
                <Icon
                  name="chevron"
                  className={`${styles.chevron} ${isOpen ? styles.turned : ""}`}
                />
              </RowButton>
              <Collapse open={isOpen}>
                <VersionBody summary={v} overview={overview} names={names} hosts={hosts} />
              </Collapse>
            </li>
          );
        })}
      </Panel>
    </section>
  );
}

/** An open version: what changed or all its rules, then what was acknowledged. */
function VersionBody({
  summary,
  overview,
  names,
  hosts,
}: {
  summary: Summary;
  overview: Overview;
  names: Names;
  hosts: readonly Host[];
}) {
  const [view, setView] = useState<"changes" | "all">("changes");
  const version = useVersion(summary.number);
  const before = useVersion(summary.number > 1 ? summary.number - 1 : null);
  const zone = overview.time_window_zone;
  if (version.isError)
    return <LoadError error={version.error} onRetry={() => void version.refetch()} />;
  if (!version.data || (summary.number > 1 && !before.data && !before.isError))
    return <Loading label="Loading the version" delay={300} />;

  const diff = diffRules(before.data?.rules ?? [], version.data.rules);
  const lines = [
    ...diff.added.map((r) => ({ rule: r, mark: "added" as const, gone: false })),
    ...diff.changed.map((c) => ({ rule: c.after, mark: "changed" as const, gone: false })),
    ...diff.removed.map((r) => ({ rule: r, mark: undefined, gone: true })),
  ];

  return (
    <div className={styles.versionBody}>
      <Segmented
        label="Show"
        hideLabel
        value={view}
        onChange={setView}
        options={[
          {
            value: "changes",
            label: summary.number === 1 ? "First version" : `Changes from ${summary.number - 1}`,
          },
          { value: "all", label: `All ${summary.rule_count} rules` },
        ]}
      />
      <div className={styles.bleed}>
        <Collapse open>
          <div className={styles.bleedIn}>
            {view === "all" ? (
              <RuleList
                label={`Rules in version ${summary.number}`}
                rules={version.data.rules}
                names={names}
                hosts={hosts}
                zone={zone}
              />
            ) : lines.length === 0 ? (
              <p className={styles.soft}>The same rules as version {summary.number - 1}.</p>
            ) : (
              <>
                <RuleColumns />
                <ul className={styles.lines} aria-label={`Changes in version ${summary.number}`}>
                  {lines.map(({ rule, mark, gone }) => (
                    <li key={`${rule.id}-${gone}`} className={gone ? styles.removed : undefined}>
                      <RuleLine
                        rule={rule}
                        names={names}
                        zone={zone}
                        mark={gone ? "removed" : mark}
                      />
                    </li>
                  ))}
                </ul>
              </>
            )}
          </div>
        </Collapse>
      </div>
      {version.data.acknowledgements.length > 0 && (
        <section className={styles.acks} aria-label="Acknowledged when published">
          <p className={styles.subhead}>Acknowledged when published</p>
          {version.data.acknowledgements.map((a) => (
            <p key={a.finding_key}>
              <b>{findingWord(a.kind)}</b> ({a.first_rule}, {a.second_rule}): {a.note}{" "}
              <span className={styles.meta}>
                by {actorWords(a.acknowledged_by)}, {absolute(a.acknowledged_at)}
              </span>
            </p>
          ))}
        </section>
      )}
    </div>
  );
}
