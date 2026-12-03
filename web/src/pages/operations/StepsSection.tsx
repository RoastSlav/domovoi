/**
 * The operation's steps, as a graph or as a timeline over the same trace. While the operation
 * runs, Follow keeps its newest open step in view.
 */
import { useState } from "react";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Checkbox, Segmented } from "../../ui/fields";
import { Panel, SectionHeading } from "../../ui/kit";
import { EmptyState } from "../../ui/states";
import { StepGraph } from "./StepGraph";
import { StepTimeline } from "./StepTimeline";
import { stepOpen } from "./tone";
import styles from "./OperationPage.module.css";

type View = "graph" | "timeline";

/** The steps section with its view choice. */
export function StepsSection({
  trace,
  finished,
  selected,
  onSelect,
}: {
  trace: Schemas["OperationTraceDto"];
  finished: boolean;
  selected: string | null;
  onSelect: (id: string) => void;
}) {
  // Too narrow for a readable graph, the outline comes first; the graph is one tap away.
  const [view, setView] = useState<View>(() =>
    typeof window !== "undefined" && window.matchMedia?.("(max-width: 640px)").matches
      ? "timeline"
      : "graph",
  );
  const [follow, setFollow] = useState(!finished);
  // Follow tracks the newest open step; with nothing open there is nothing to follow.
  const current = trace.steps.filter((s) => stepOpen(s.outcome)).at(-1)?.id;
  const count = trace.steps.length;

  return (
    <section aria-labelledby="steps-title">
      <SectionHeading id="steps-title" note={`${count} ${count === 1 ? "step" : "steps"}`}>
        Steps
      </SectionHeading>
      <Panel className={styles.steps}>
        {count === 0 ? (
          <EmptyState>No steps yet. The first one appears when the operation starts.</EmptyState>
        ) : (
          <>
            <div className={styles.stepsBar}>
              <Segmented<View>
                label="Show as"
                value={view}
                onChange={setView}
                options={[
                  { value: "graph", label: "Graph" },
                  { value: "timeline", label: "Timeline" },
                ]}
              />
              {!finished && current && view === "graph" && (
                <Checkbox checked={follow} onChange={setFollow}>
                  Follow the newest step
                </Checkbox>
              )}
            </div>
            {/* Switching views changes the height; the collapse glides it instead of jumping. */}
            <Collapse open>
              {view === "graph" ? (
                <StepGraph
                  trace={trace}
                  selected={selected}
                  onSelect={onSelect}
                  current={current}
                  follow={follow && !finished}
                />
              ) : (
                <StepTimeline steps={trace.steps} selected={selected} onSelect={onSelect} />
              )}
            </Collapse>
          </>
        )}
      </Panel>
    </section>
  );
}
