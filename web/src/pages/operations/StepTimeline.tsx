/**
 * The operation's steps as a timeline: grouped by cycle, oldest first, on a running-stitch line.
 * It is the graph's outline too, so every step is reachable as a plain list.
 */
import type { Schemas } from "../../api/client";
import { localizeTimes } from "../../ui/localTimes";
import { Icon } from "../../ui/icons";
import { RowButton } from "../../ui/kit";
import { StitchedBadge, StitchRhombus } from "../../ui/Stitch";
import { relative } from "../incidents/Time";
import { stepLook, phaseWord, stepKindLook, stepOpen } from "./tone";
import styles from "./StepTimeline.module.css";

type Step = Schemas["TraceStepDto"];

function clockOf(iso: string): string {
  return new Date(iso).toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
  });
}

/** The steps of `trace` by cycle; choosing one opens it beside the list. */
export function StepTimeline({
  steps,
  selected,
  onSelect,
}: {
  steps: readonly Step[];
  selected: string | null;
  onSelect: (id: string) => void;
}) {
  const cycles = [...new Set(steps.map((s) => s.cycle))].sort((a, b) => a - b);
  return (
    <ol className={styles.route} aria-label="The operation's steps in order">
      {cycles.map((cycle) => (
        <li key={cycle} className={styles.group}>
          <p className={styles.cycle}>
            <span>{`Cycle ${cycle + 1}`}</span>
          </p>
          <ol>
            {steps
              .filter((s) => s.cycle === cycle)
              .map((step) => {
                const kind = stepKindLook(step.kind);
                const outcome = stepLook(step);
                const at = step.started_at ?? step.ended_at;
                return (
                  <li key={step.id}>
                    <RowButton
                      className={styles.entry}
                      aria-pressed={step.id === selected}
                      onClick={() => onSelect(step.id)}
                    >
                      <span className={styles.time}>
                        {at ? <time dateTime={at}>{clockOf(at)}</time> : "–"}
                      </span>
                      <span className={styles.node}>
                        <StitchedBadge tone={outcome.tone} label={outcome.label}>
                          <Icon name={kind.icon} size={15} />
                        </StitchedBadge>
                      </span>
                      <span className={styles.text}>
                        <span className={styles.what}>
                          <b>
                            {kind.label}
                            {stepOpen(step.outcome) && (
                              <StitchRhombus className={styles.live} size={9} />
                            )}
                          </b>
                          <span className={styles.phase}>{phaseWord(step.phase)}</span>
                        </span>
                        <span className={styles.summary}>
                          <span className={styles[outcome.tone]}>{outcome.label}</span>
                          {step.summary ? ` · ${localizeTimes(step.summary)}` : ""}
                          {at ? <span className={styles.ago}> · {relative(at)}</span> : null}
                        </span>
                      </span>
                    </RowButton>
                  </li>
                );
              })}
          </ol>
        </li>
      ))}
    </ol>
  );
}
