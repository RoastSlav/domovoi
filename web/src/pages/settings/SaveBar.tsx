/**
 * The save bar at the foot of a group: how many changes wait, Discard, and Review and save. The
 * review opens above the bar in place: each change from what it was to what it becomes, the
 * password field only when a change needs it (with why), then Save and restart. While the hub
 * restarts the bar names each real step and the seconds it has taken; it ends on Applied with a
 * drawn check, or on Not applied with the hub's reason and the changes put back to edit.
 * The bar glides in and out, and keeps what it showed while it closes.
 */
import { useEffect, useId, useState } from "react";
import { Collapse } from "../../ui/Collapse";
import { Button } from "../../ui/kit";
import type { Phase } from "./apply";
import type { ReviewRow } from "./review";
import { PhaseLine } from "./PhaseLine";
import styles from "./Settings.module.css";

type View = { rows: ReviewRow[]; phase: Phase; group: string };

/** The bar. */
export function SaveBar({
  rows,
  group,
  phase,
  onSubmit,
  onDiscard,
  onDone,
  onReload,
}: {
  rows: ReviewRow[];
  group: string;
  phase: Phase;
  onSubmit: (password?: string) => void;
  onDiscard: () => void;
  onDone: () => void;
  onReload: () => void;
}) {
  const id = useId();
  const [reviewing, setReviewing] = useState(false);
  const [password, setPassword] = useState("");
  const busy = phase.at === "saving" || phase.at === "restarting";
  const visible = rows.length > 0 || phase.at !== "idle";
  // What the bar shows is held while it closes, so it never empties as it glides shut.
  const [view, setView] = useState<View>({ rows, phase, group });
  const viewKey = JSON.stringify({ r: rows.map((r) => [r.path, r.becomes]), p: phase.at, group });
  const [heldKey, setHeldKey] = useState(viewKey);
  if (visible && heldKey !== viewKey) {
    setHeldKey(viewKey);
    setView({ rows, phase, group });
  }
  // A save that went through closes the review and forgets the password.
  const [seenPhase, setSeenPhase] = useState(phase.at);
  if (seenPhase !== phase.at) {
    setSeenPhase(phase.at);
    if (phase.at === "restarting" || phase.at === "later") {
      setReviewing(false);
      setPassword("");
    }
  }

  // An applied change says so for a moment, then the bar closes by itself.
  useEffect(() => {
    if (phase.at !== "applied" && phase.at !== "later") return;
    const timer = window.setTimeout(onDone, 6000);
    return () => window.clearTimeout(timer);
  }, [phase.at, onDone]);

  const needs = view.rows.filter((r) => r.stepUp);
  const why = [...new Set(needs.map((r) => r.stepUp))].join("; ");
  const blocked = needs.length > 0 && !password ? "Enter your password." : undefined;
  const count = view.rows.length;

  return (
    <div className={styles.saveDock}>
      <Collapse open={visible}>
        {/* The space around the bar is inside the fold, so the page grows and shrinks with it. */}
        <div className={styles.barSpace}>
          <div className={styles.saveBar} aria-label="Unsaved settings" role="region">
            <Collapse open={reviewing && count > 0 && !busy}>
              <form
                className={styles.review}
                onSubmit={(e) => {
                  e.preventDefault();
                  if (!blocked) onSubmit(password);
                }}
              >
                <ul className={styles.reviewList}>
                  {view.rows.map((r) => (
                    <li key={r.path} className={styles.reviewRow}>
                      <span className={styles.reviewWhat}>
                        {r.label}
                        <small>{r.section}</small>
                      </span>
                      <span className={styles.reviewChange}>
                        <span className={styles.was}>{r.was}</span>
                        <span aria-hidden="true">→</span>
                        <span className="visually-hidden">becomes</span>
                        <strong>{r.becomes}</strong>
                      </span>
                    </li>
                  ))}
                </ul>
                {needs.length > 0 && (
                  <div className={styles.passwordRow}>
                    <label htmlFor={`${id}-pw`} className={styles.label}>
                      Your password
                    </label>
                    <input
                      id={`${id}-pw`}
                      type="password"
                      autoComplete="current-password"
                      value={password}
                      onChange={(e) => setPassword(e.target.value)}
                    />
                    <small>Asked because {why}.</small>
                  </div>
                )}
                <p className={styles.soft}>
                  Saving restarts the hub with the change; it takes a few seconds and open pages
                  reconnect by themselves.
                </p>
                <div className={styles.formActions}>
                  <Button onClick={() => setReviewing(false)}>Keep editing</Button>
                  <Button type="submit" variant="primary" icon="check" disabledReason={blocked}>
                    Save and restart
                  </Button>
                </div>
              </form>
            </Collapse>
            <div className={styles.barLine}>
              <PhaseLine phase={view.phase} count={count} group={view.group} onReload={onReload} />
              <span className={styles.barActions}>
                {count > 0 && !busy && (
                  <>
                    <Button onClick={onDiscard}>Discard</Button>
                    {!reviewing && (
                      <Button variant="primary" onClick={() => setReviewing(true)}>
                        Review and save…
                      </Button>
                    )}
                  </>
                )}
                {count === 0 && !busy && view.phase.at !== "idle" && (
                  <Button onClick={onDone}>Close</Button>
                )}
              </span>
            </div>
          </div>
        </div>
      </Collapse>
    </div>
  );
}
