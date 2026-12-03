/**
 * Replay: re-run the draft or a published version over the recorded decisions and see what
 * would change. Writes nothing.
 */
import { useState } from "react";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Select } from "../../ui/fields";
import { Button, Panel, SectionHeading } from "../../ui/kit";
import { Result } from "../incidents/Result";
import { usePolicyCommands, useVersions } from "./queries";
import { ReplayItems, ReplaySummary } from "./Replay";
import type { Names } from "./words";
import styles from "./Policy.module.css";

type Overview = Schemas["PolicyOverviewDto"];

/** The replay card. */
export function ShadowReplay({ overview, names }: { overview: Overview; names: Names }) {
  const versions = useVersions();
  const { simulate } = usePolicyCommands();
  const options = [
    ...(overview.draft
      ? [{ value: "draft", label: `The draft (revision ${overview.draft.revision})` }]
      : []),
    ...(versions.data ?? []).map((v) => ({
      value: String(v.number),
      label: `Version ${v.number}`,
    })),
  ];
  const [chosen, setChosen] = useState<string | null>(null);
  const source = chosen ?? options[0]?.value ?? "";

  const run = () => {
    const rules: Schemas["RulesSourceDto"] =
      source === "draft" ? { source: "draft" } : { source: "version", number: Number(source) };
    simulate.mutate({ rules, limit: 200 });
  };

  return (
    <section className={styles.section} aria-labelledby="replay-title">
      <SectionHeading
        id="replay-title"
        note="re-runs rules over what was recorded; changes nothing"
      >
        Replay
      </SectionHeading>
      <Panel className={styles.card}>
        <div className={styles.toolbar}>
          <Select
            label="Rules"
            layout="stacked"
            value={source}
            onChange={setChosen}
            options={options.length ? options : [{ value: "", label: "No draft or version yet" }]}
          />
          <Button
            icon="play"
            disabledReason={
              !options.length
                ? "Start a draft or publish a version first."
                : simulate.isPending
                  ? "Replaying…"
                  : undefined
            }
            onClick={run}
          >
            Replay the last 200
          </Button>
        </div>
        {simulate.isError && <Result of={simulate} success="" />}
        <div className={`${styles.bleed} ${styles.bleedCard}`}>
          <Collapse open={simulate.isSuccess}>
            {simulate.data && (
              <div className={`${styles.replayOut} ${styles.bleedIn}`}>
                {simulate.data.truncated && (
                  <p className={styles.meta}>More were recorded than were re-run.</p>
                )}
                <ReplaySummary summary={simulate.data.summary} />
                {simulate.data.summary.changed > 0 && (
                  <ReplayItems items={simulate.data.items} names={names} />
                )}
              </div>
            )}
          </Collapse>
        </div>
      </Panel>
    </section>
  );
}
