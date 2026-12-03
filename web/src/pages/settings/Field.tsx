/**
 * One setting: its label, the control for its kind, and one line saying what it does, its
 * default, or why it cannot be changed here (set in `hub.toml` or the environment). A changed
 * field reads stronger and offers Undo; a secret is never shown, only set, replaced or cleared.
 */
import { useId, useState } from "react";
import { Checkbox, Select } from "../../ui/fields";
import { Icon } from "../../ui/icons";
import { Button, Tag } from "../../ui/kit";
import { isSecretOp, lockedBy, type Draft, type Json } from "./model";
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

function hint({ spec, fallback, description, origin }: FieldState): string {
  const lock = lockedBy(origin);
  if (lock === "file") return "Set in hub.toml. Change it there and restart the hub.";
  if (lock === "env") return `Set by the environment variable ${origin.slice(4)}.`;
  return spec.help ?? description ?? (fallback !== null ? `Default ${shown(fallback)}.` : "");
}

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
  const { spec, saved, draft, fallback, problem } = state;
  const locked = lockedBy(state.origin) !== null;
  const changed = draft !== undefined;
  const value: Json | undefined = changed && !isSecretOp(draft) ? (draft as Json) : saved;
  const line = problem ?? hint(state);

  const control = (() => {
    switch (spec.kind) {
      case "bool":
        return (
          <Checkbox
            checked={Boolean(value ?? fallback)}
            disabled={locked}
            onChange={(checked) => onChange(checked)}
          >
            {spec.label}
          </Checkbox>
        );
      case "select":
        return (
          <Select
            label={spec.label}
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
            onChange={onChange}
            onUndo={onUndo}
          />
        );
      default:
        return (
          <span className={styles.inputRow}>
            <input
              id={id}
              value={shown(value)}
              disabled={locked}
              inputMode={spec.kind === "number" ? "decimal" : undefined}
              type={spec.kind === "url" ? "url" : "text"}
              placeholder={spec.placeholder ?? (fallback !== null ? shown(fallback) : "")}
              aria-invalid={problem ? true : undefined}
              aria-describedby={`${id}-hint`}
              onChange={(e) => onChange(parse(spec.kind, e.target.value))}
            />
            {spec.unit && <span className={styles.unit}>{spec.unit}</span>}
          </span>
        );
    }
  })();

  return (
    <div
      className={`${styles.field} ${spec.wide ? styles.wide : ""}`}
      data-changed={changed || undefined}
      data-locked={locked || undefined}
    >
      {spec.kind !== "bool" && spec.kind !== "select" && (
        <label htmlFor={id} className={styles.label}>
          {spec.label}
          {locked && <Icon name="lock" size={12} className={styles.lockIcon} />}
        </label>
      )}
      {control}
      <span className={styles.hintRow}>
        <small id={`${id}-hint`} className={problem ? styles.problem : undefined}>
          {line}
        </small>
        {changed && (
          <Button variant="link" onClick={onUndo}>
            Undo
          </Button>
        )}
      </span>
    </div>
  );
}

function parse(kind: FieldSpec["kind"], text: string): Draft {
  if (text.trim() === "") return null;
  if (kind === "number" && /^-?\d+(\.\d+)?$/.test(text.trim())) return Number(text.trim());
  return text;
}

function SecretControl({
  id,
  saved,
  draft,
  locked,
  onChange,
  onUndo,
}: {
  id: string;
  saved: Json | undefined;
  draft: Draft | undefined;
  locked: boolean;
  onChange: (next: Draft) => void;
  onUndo: () => void;
}) {
  const [editing, setEditing] = useState(false);
  const isSet = saved !== undefined && saved !== null;
  const typed = draft && isSecretOp(draft) && "set" in draft ? draft.set : "";
  const clearing = Boolean(draft && isSecretOp(draft) && "clear" in draft);
  if (editing || typed) {
    return (
      <input
        id={id}
        type="password"
        autoComplete="off"
        value={typed}
        placeholder={isSet ? "The new value" : "Paste it here"}
        onChange={(e) => (e.target.value ? onChange({ set: e.target.value }) : onUndo())}
        onBlur={() => !typed && setEditing(false)}
      />
    );
  }
  return (
    <span className={styles.secretRow}>
      {clearing ? (
        <Tag tone="ochre" icon="trash">
          Will be cleared
        </Tag>
      ) : isSet ? (
        <Tag tone="sage" icon="key">
          Set
        </Tag>
      ) : (
        <Tag tone="soft" icon="key">
          Not set
        </Tag>
      )}
      {!locked && !clearing && (
        <Button variant="link" id={id} onClick={() => setEditing(true)}>
          {isSet ? "Replace…" : "Set…"}
        </Button>
      )}
      {!locked && isSet && !clearing && (
        <Button variant="link" onClick={() => onChange({ clear: true })}>
          Clear
        </Button>
      )}
    </span>
  );
}
