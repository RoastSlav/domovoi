/**
 * The switch that turns a whole section on or off, drawn in the section's heading: its own words,
 * the On/Off box, and the same Undo slot as every other setting. A switch set in `hub.toml` or
 * the environment is read-only, with the lock and where it is set.
 */
import { useId } from "react";
import { Switch } from "../../ui/fields";
import { Icon } from "../../ui/icons";
import { Button } from "../../ui/kit";
import type { FieldState } from "./Field";
import { lockedBy, type Draft } from "./model";
import styles from "./Settings.module.css";

/** Whether the section's switch reads on now (the change if there is one, else saved, else default). */
export function isOn(state: FieldState): boolean {
  const { draft, saved, fallback } = state;
  // A change to null puts the setting back to its default.
  if (draft !== undefined) return (draft ?? fallback) === true;
  return (saved ?? fallback) === true;
}

/** The section's switch. */
export function Master({
  state,
  onChange,
  onUndo,
}: {
  state: FieldState;
  onChange: (next: Draft) => void;
  onUndo: () => void;
}) {
  const id = useId();
  const lock = lockedBy(state.origin);
  const changed = state.draft !== undefined;
  return (
    <div className={styles.master} data-changed={changed || undefined}>
      <label id={`${id}-label`} htmlFor={id} className={styles.masterLabel}>
        {state.spec.label}
        {lock && (
          <span className={styles.lockTag}>
            <Icon name="lock" size={12} />
            {lock === "env" ? state.origin.slice(4) : "hub.toml"}
          </span>
        )}
      </label>
      <div className={styles.masterSwitch}>
        <Switch
          id={id}
          checked={isOn(state)}
          disabled={lock !== null}
          labelledBy={`${id}-label`}
          onChange={(checked) => onChange(checked)}
        />
      </div>
      <div className={styles.settingSlot}>
        {changed && (
          <Button
            icon="undo"
            className={styles.slotButton}
            aria-label="Undo"
            title="Undo"
            onClick={onUndo}
          />
        )}
      </div>
    </div>
  );
}
