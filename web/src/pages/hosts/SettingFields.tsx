/**
 * The fields of the check editor: a number with its unit and the agent's value, a list of names
 * as chips (with suggestions from this host), and per-disk free-space levels.
 */
import { useId, useState, type KeyboardEvent } from "react";
import { Icon } from "../../ui/icons";
import { Button, RowButton } from "../../ui/kit";
import type { ListSetting, NumberSetting } from "./checkCatalog";
import { num } from "./checkSettings";
import styles from "./Checks.module.css";

/** A number setting. Empty text means "the agent's value". */
export function NumberField({
  setting,
  text,
  agent,
  problem,
  onText,
}: {
  setting: NumberSetting;
  text: string;
  agent: number | null;
  problem?: string;
  onText: (text: string) => void;
}) {
  const id = useId();
  const own = text.trim() !== "";
  const hint = problem
    ? problem
    : `${setting.help} ${agent !== null ? `Agent: ${num(agent)} ${setting.unit}.` : "Off unless set."}`;
  return (
    <div className={styles.field} data-own={own || undefined}>
      <label htmlFor={id}>{setting.label}</label>
      <div className={styles.numberRow}>
        <input
          id={id}
          inputMode="decimal"
          value={text}
          placeholder={agent !== null ? num(agent) : "off"}
          aria-invalid={problem ? true : undefined}
          aria-describedby={`${id}-hint`}
          onChange={(e) => onText(e.target.value)}
        />
        <span className={styles.unit}>{setting.unit}</span>
        {own && (
          <Button variant="link" onClick={() => onText("")}>
            {agent !== null ? `Use ${num(agent)}` : "Clear"}
          </Button>
        )}
      </div>
      <small id={`${id}-hint`} className={problem ? styles.problem : undefined}>
        {hint}
      </small>
    </div>
  );
}

/** A list of names: chips with a remove button, and a field that adds on Enter. */
export function ListField({
  setting,
  items,
  suggestions,
  onChange,
}: {
  setting: ListSetting;
  items: readonly string[];
  suggestions: readonly string[];
  onChange: (items: string[]) => void;
}) {
  const id = useId();
  const [draft, setDraft] = useState("");
  const add = () => {
    const names = draft
      .split(/[,\s]+/)
      .map((s) => s.trim())
      .filter((s) => s && !items.includes(s));
    if (names.length) onChange([...items, ...names]);
    setDraft("");
  };
  const keyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter" || e.key === ",") {
      e.preventDefault();
      add();
    } else if (e.key === "Backspace" && draft === "" && items.length) {
      onChange(items.slice(0, -1));
    }
  };
  const offered = suggestions.filter((s) => !items.includes(s));
  return (
    <div className={`${styles.field} ${styles.wide}`}>
      <label htmlFor={id}>{setting.label}</label>
      <div className={styles.tokens}>
        {items.map((item) => (
          <span key={item} className={styles.token}>
            <code>{item}</code>
            <RowButton
              className={styles.tokenRemove}
              aria-label={`Remove ${item}`}
              onClick={() => onChange(items.filter((i) => i !== item))}
            >
              <Icon name="close" size={12} />
            </RowButton>
          </span>
        ))}
        <input
          id={id}
          value={draft}
          list={offered.length ? `${id}-suggest` : undefined}
          placeholder={items.length ? "Add another" : setting.placeholder}
          aria-describedby={`${id}-hint`}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={keyDown}
          onBlur={add}
        />
        {offered.length > 0 && (
          <datalist id={`${id}-suggest`}>
            {offered.map((s) => (
              <option key={s} value={s} />
            ))}
          </datalist>
        )}
      </div>
      <small id={`${id}-hint`}>
        {setting.help} Press Enter after each one.
        {offered.length > 0 ? ` Suggestions come from this host.` : ""}
      </small>
    </div>
  );
}

/** One disk with its own levels, as edited (text, so partial numbers can be typed). */
export type MountRow = { mount: string; warning: string; critical: string };

/** Per-disk free-space levels. */
export function MountsField({
  rows,
  mounts,
  onChange,
}: {
  rows: readonly MountRow[];
  mounts: readonly string[];
  onChange: (rows: MountRow[]) => void;
}) {
  const id = useId();
  const set = (i: number, patch: Partial<MountRow>) =>
    onChange(rows.map((r, j) => (j === i ? { ...r, ...patch } : r)));
  return (
    <fieldset className={`${styles.field} ${styles.wide} ${styles.mounts}`}>
      <legend>Disks with their own levels</legend>
      {rows.map((r, i) => (
        <div key={i} className={styles.mountRow}>
          <input
            aria-label="Mount point"
            value={r.mount}
            list={`${id}-mounts`}
            placeholder="/srv"
            onChange={(e) => set(i, { mount: e.target.value })}
          />
          <label>
            <span>Warn below</span>
            <input
              inputMode="decimal"
              value={r.warning}
              onChange={(e) => set(i, { warning: e.target.value })}
            />
            %
          </label>
          <label>
            <span>Critical below</span>
            <input
              inputMode="decimal"
              value={r.critical}
              onChange={(e) => set(i, { critical: e.target.value })}
            />
            %
          </label>
          <Button
            variant="link"
            aria-label={`Remove ${r.mount || "this disk"}`}
            onClick={() => onChange(rows.filter((_, j) => j !== i))}
          >
            Remove
          </Button>
        </div>
      ))}
      <datalist id={`${id}-mounts`}>
        {mounts.map((m) => (
          <option key={m} value={m} />
        ))}
      </datalist>
      <div>
        <Button
          variant="link"
          icon="disk"
          onClick={() => onChange([...rows, { mount: "", warning: "", critical: "" }])}
        >
          Add a disk
        </Button>
      </div>
    </fieldset>
  );
}
