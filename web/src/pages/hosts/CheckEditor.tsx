/**
 * Editing one check's override: on or off, how often, and its thresholds. Numbers get number
 * fields; lists and tables are edited as JSON. The agent checks the result again when it arrives.
 */
import { useState, type FormEvent } from "react";
import type { Schemas } from "../../api/client";
import { Checkbox } from "../../ui/fields";
import { Button } from "../../ui/kit";
import styles from "./HostPage.module.css";

type Settings = Schemas["CheckSettingsDto"];

/** A threshold's text in a field: the number, or JSON for anything else. */
function asText(value: unknown): string {
  return typeof value === "number" ? String(value) : JSON.stringify(value);
}

/** Parses a field back: numbers stay numbers, anything else must be JSON. */
function fromText(text: string, was: unknown): { value?: unknown; problem?: string } {
  if (typeof was === "number" || /^-?\d+(\.\d+)?$/.test(text.trim())) {
    const n = Number(text);
    return Number.isFinite(n) && text.trim() !== "" ? { value: n } : { problem: "Enter a number." };
  }
  try {
    return { value: JSON.parse(text) };
  } catch {
    return { problem: "Write it as JSON, as shown." };
  }
}

/** The editor for check `name`, starting from the agent's settings with the override on top. */
export function CheckEditor({
  name,
  reported,
  override,
  pending,
  onSave,
  onReset,
  onCancel,
}: {
  name: string;
  reported: Settings | null | undefined;
  override: Settings | null | undefined;
  pending: boolean;
  onSave: (settings: Settings) => void;
  onReset: () => void;
  onCancel: () => void;
}) {
  const base = { ...(reported?.thresholds ?? {}), ...(override?.thresholds ?? {}) } as Record<
    string,
    unknown
  >;
  const [enabled, setEnabled] = useState(override?.enabled ?? reported?.enabled ?? true);
  const [interval, setEvery] = useState(
    String(override?.interval_seconds ?? reported?.interval_seconds ?? ""),
  );
  const [fields, setFields] = useState(() =>
    Object.fromEntries(Object.entries(base).map(([k, v]) => [k, asText(v)])),
  );
  const parsed = Object.entries(fields).map(([k, text]) => [k, fromText(text, base[k])] as const);
  const bad = parsed.find(([, r]) => r.problem);
  const seconds = Number(interval);
  const missing = bad
    ? `${bad[0]}: ${bad[1].problem}`
    : interval && !(Number.isInteger(seconds) && seconds > 0)
      ? "The interval is whole seconds."
      : undefined;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (missing) return;
    onSave({
      enabled,
      interval_seconds: interval ? seconds : null,
      // The API types thresholds as an empty object; each check defines its own keys.
      thresholds: Object.fromEntries(
        parsed.map(([k, r]) => [k, r.value]),
      ) as Settings["thresholds"],
    });
  };

  return (
    <form className={styles.editor} onSubmit={submit} aria-label={`Edit ${name}`}>
      <Checkbox
        checked={enabled}
        onChange={setEnabled}
        description="Off stops this check on this host."
      >
        Run this check
      </Checkbox>
      <label className={styles.field}>
        <span>How often, in seconds</span>
        <input
          type="number"
          inputMode="numeric"
          min={10}
          value={interval}
          placeholder="The check's own interval"
          onChange={(e) => setEvery(e.target.value)}
        />
      </label>
      {Object.keys(fields).length > 0 && (
        <fieldset className={styles.thresholds}>
          <legend>Thresholds</legend>
          {Object.entries(fields).map(([key, text]) => (
            <label key={key} className={styles.field}>
              <span>{key.replaceAll("_", " ")}</span>
              <input
                value={text}
                className={typeof base[key] === "number" ? undefined : styles.mono}
                onChange={(e) => setFields({ ...fields, [key]: e.target.value })}
              />
            </label>
          ))}
        </fieldset>
      )}
      <div className={styles.formActions}>
        <Button type="submit" variant="primary" disabledReason={pending ? "Saving…" : missing}>
          Save
        </Button>
        {override && (
          <Button onClick={onReset} disabledReason={pending ? "Saving…" : undefined}>
            Use the agent's settings
          </Button>
        )}
        <Button variant="link" onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
