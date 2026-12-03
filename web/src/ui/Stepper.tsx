/** Numbered steps on a running stitch: finished ones ticked, the current one marked with the rhombus. */
import { Icon } from "./icons";
import { StitchRhombus } from "./Stitch";
import styles from "./Stepper.module.css";

/** The steps of a guided flow; `current` past the last step ticks them all. */
export function Stepper({ steps, current }: { steps: readonly string[]; current: number }) {
  return (
    <ol className={styles.stepper} aria-label="Steps">
      {steps.map((label, i) => (
        <li
          key={label}
          className={i < current ? styles.done : i === current ? styles.current : undefined}
          aria-current={i === current ? "step" : undefined}
        >
          <span className={styles.marker} aria-hidden="true">
            {i < current ? (
              <Icon name="check" size={13} />
            ) : i === current ? (
              <StitchRhombus size={10} />
            ) : (
              i + 1
            )}
          </span>
          {label}
        </li>
      ))}
    </ol>
  );
}
