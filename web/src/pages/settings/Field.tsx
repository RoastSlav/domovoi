/**
 * One setting as one row: its name and a line on what it does on the left, its control on the
 * right, and a slot at the end for Undo (or Clear, for a saved secret). Every control is the same
 * box, whatever its kind, so the rows line up. A setting from `hub.toml` or the environment is
 * read-only, with a lock and where it is set beside its name. A changed setting turns ochre.
 */
import { useId } from "react";
import { Select, Switch } from "../../ui/fields";
import { Icon } from "../../ui/icons";
import { Slot } from "./Slot";
import { isSecretOp, lockedBy, shortHelp, statedDefault, type Draft, type Json } from "./model";
import { SecretControl, secretIsSet } from "./SecretControl";
import type { FieldSpec } from "./spec";
import { TokenField } from "./TokenField";
import styles from "./Settings.module.css";

/** Everything a field needs to draw itself. */
export type FieldState = {
  spec: FieldSpec;
  saved: Json | undefined;
  draft: Draft | undefined;
  fallback: Json;
  description?: string;
  origin: string;
  problem?: string;
};

const shown = (v: Json | undefined) =>
  v === null || v === undefined ? "" : Array.isArray(v) ? v.join(", ") : String(v);

function hint({ spec, fallback, description }: FieldState): string {
  return (
    spec.help ?? shortHelp(description) ?? (fallback !== null ? `Default ${shown(fallback)}.` : "")
  );
}

function parse({ kind, scale }: FieldSpec, text: string): Draft {
  if (text.trim() === "") return null;
  if (kind === "number" && /^-?\d+(\.\d+)?$/.test(text.trim())) {
    const n = Number(text.trim());
    return scale ? Math.round(n * scale) : n;
  }
  return text;
}

/** A value as the field shows it: a scaled number in its display unit, else as stored. */
const display = (spec: FieldSpec, v: Json | undefined) =>
  spec.scale && typeof v === "number" ? String(Number((v / spec.scale).toFixed(6))) : shown(v);

/** The field. `onChange` gets the new value; `null` means "back to the default". */
export function Field({
  state,
  onChange,
  onUndo,
}: {
  state: FieldState;
  onChange: (next: Draft) => void;
  onUndo: () => void;
}) {
  const id = useId();
  const hintId = `${id}-hint`;
  const labelId = `${id}-label`;
  const { spec, saved, draft, fallback, problem } = state;
  const lock = lockedBy(state.origin);
  const locked = lock !== null;
  const changed = draft !== undefined;
  const value: Json | undefined = changed && !isSecretOp(draft) ? (draft as Json) : saved;
  const example =
    fallback !== null ? display(spec, fallback) : (statedDefault(state.description) ?? "");

  const control = (() => {
    switch (spec.kind) {
      case "bool":
        return (
          <Switch
            id={id}
            checked={Boolean(value ?? fallback)}
            disabled={locked}
            labelledBy={labelId}
            describedBy={hintId}
            onChange={(checked) => onChange(checked)}
          />
        );
      case "select":
        if (locked) {
          const label = spec.options?.find((o) => o.value === value)?.label ?? shown(value);
          return (
            <span className={styles.box}>
              <input id={id} disabled value={label} aria-describedby={hintId} />
            </span>
          );
        }
        return (
          <Select
            label={spec.label}
            hideLabel
            layout="form"
            value={shown(value)}
            options={[
              { value: "", label: fallback ? `Default (${shown(fallback)})` : "Not set" },
              ...(spec.options ?? []),
            ]}
            onChange={(next) => onChange(next === "" ? null : next)}
          />
        );
      case "list":
      case "ids":
        return (
          <TokenField
            id={id}
            items={Array.isArray(value) ? value.map(String) : []}
            placeholder={spec.placeholder}
            disabled={locked}
            onChange={(items) => onChange(items.length ? items : null)}
          />
        );
      case "secret":
        return (
          <SecretControl
            id={id}
            saved={saved}
            draft={draft}
            locked={locked}
            describedBy={hintId}
            onChange={onChange}
            onUndo={onUndo}
          />
        );
      default:
        return (
          <span className={styles.box}>
            <input
              id={id}
              value={display(spec, value)}
              disabled={locked}
              inputMode={spec.kind === "number" ? "decimal" : undefined}
              type={spec.kind === "url" ? "url" : "text"}
              placeholder={example || spec.placeholder}
              aria-invalid={problem ? true : undefined}
              aria-describedby={hintId}
              onChange={(e) => onChange(parse(spec, e.target.value))}
            />
            {spec.unit && <span className={styles.unit}>{spec.unit}</span>}
          </span>
        );
    }
  })();

  const clearable = spec.kind === "secret" && secretIsSet(saved) && !locked;

  return (
    <div
      className={styles.setting}
      data-path={spec.path}
      data-changed={changed || undefined}
      data-locked={locked || undefined}
    >
      <div className={styles.settingText}>
        <label id={labelId} htmlFor={id} className={styles.settingName}>
          {spec.label}
          {locked && (
            <span className={styles.lockTag}>
              <Icon name="lock" size={12} />
              {lock === "env" ? state.origin.slice(4) : "hub.toml"}
            </span>
          )}
        </label>
        <small id={hintId} className={problem ? styles.problem : undefined}>
          {problem ?? hint(state)}
        </small>
      </div>
      <div className={styles.settingControl}>{control}</div>
      <Slot
        onUndo={changed ? onUndo : undefined}
        onClear={clearable ? () => onChange({ clear: true }) : undefined}
      />
    </div>
  );
}
