/**
 * The words on the save bar for where a save is. A restart names its real steps (saved, the
 * hub restarting with the seconds it has taken, back with the change); a result rises in, a
 * success check draws itself and a failure shakes once.
 */
import { useEffect, useState } from "react";
import { Icon } from "../../ui/icons";
import { Button, StatusText } from "../../ui/kit";
import { PopOnChange } from "../../ui/PopOnChange";
import type { Phase } from "./apply";
import styles from "./Settings.module.css";

function useSeconds(since: number | null) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (since === null) return;
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [since]);
  return since === null ? 0 : Math.max(0, Math.round((now - since) / 1000));
}

const changes = (n: number) => (n === 1 ? "1 unsaved change" : `${n} unsaved changes`);

/** The line. */
export function PhaseLine({
  phase,
  count,
  group,
  onReload,
}: {
  phase: Phase;
  count: number;
  group: string;
  onReload: () => void;
}) {
  const seconds = useSeconds(phase.at === "restarting" ? phase.since : null);
  const pending = count > 0 ? ` · ${changes(count)} in ${group}` : "";
  switch (phase.at) {
    case "saving":
      return (
        <span className={styles.phase} role="status">
          <Icon name="running" className={styles.turning} /> Saving…
        </span>
      );
    case "restarting":
      return (
        <span className={styles.phase} role="status">
          <StatusText tone="sage" icon="check">
            Saved as revision {phase.revision}
          </StatusText>
          <span className={styles.step}>
            <Icon name="running" className={styles.turning} />
            The hub is restarting with it · {seconds} s
          </span>
          {seconds > 30 && (
            <span className={styles.soft}>
              Slower than usual; still waiting for it to come back.
            </span>
          )}
        </span>
      );
    case "applied":
      return (
        <span className={`${styles.phase} ${styles.riseIn}`} role="status">
          <span className={styles.drawnCheck} aria-hidden="true">
            <svg viewBox="0 0 16 16">
              <path className="draw-in" pathLength={1} d="M3 8.5l3.2 3L13 4.5" />
            </svg>
          </span>
          <span>
            Applied. The hub is running revision {phase.revision}.
            {phase.warnings.map((w) => (
              <span key={w} className={styles.warn}>
                {" "}
                But {w}.
              </span>
            ))}
          </span>
          {pending && <span className={styles.soft}>{pending}</span>}
        </span>
      );
    case "later":
      return (
        <span className={`${styles.phase} ${styles.riseIn}`} role="status">
          <StatusText tone="sage" icon="check">
            Saved as revision {phase.revision}; it applies the next time the hub starts.
          </StatusText>
        </span>
      );
    case "rolledBack":
      return (
        <span className={`${styles.phase} ${styles.shake}`} role="alert">
          <StatusText tone="red" icon="alert">
            Not applied. {phase.message || "The hub could not use the change."} The previous
            settings are back; your changes are here to fix.
          </StatusText>
        </span>
      );
    case "problems":
      return (
        <span className={`${styles.phase} ${styles.shake}`} role="alert">
          <StatusText tone="red" icon="alert">
            {phase.count === 1 ? "One problem is" : `${phase.count} problems are`} marked on the
            fields. Nothing was saved.
          </StatusText>
        </span>
      );
    case "password":
      return (
        <span className={`${styles.phase} ${styles.shake}`} role="alert">
          <StatusText tone="red" icon="alert">
            {phase.message}
          </StatusText>
        </span>
      );
    case "stale":
      return (
        <span className={styles.phase} role="alert">
          <StatusText tone="ochre" icon="alert">
            The settings were changed elsewhere. Your changes are kept.
          </StatusText>
          <Button icon="refresh" onClick={onReload}>
            Load the new ones
          </Button>
        </span>
      );
    case "failed":
      return (
        <span className={`${styles.phase} ${styles.shake}`} role="alert">
          <StatusText tone="red" icon="alert">
            Not saved: {phase.message}
          </StatusText>
        </span>
      );
    default:
      return (
        <span className={styles.phase}>
          <span>
            <PopOnChange value={String(count)}>
              <strong>{count}</strong>
            </PopOnChange>
            {count === 1 ? " unsaved change" : " unsaved changes"} in {group}
          </span>
        </span>
      );
  }
}
