/** Form controls for filters and forms: a select and a search field, styled as one family. */
import { useId } from "react";
import { Icon } from "./icons";
import styles from "./fields.module.css";

/** One choice in a `Select`. */
export type Option<T extends string> = { value: T; label: string };

type SelectProps<T extends string> = {
  /** Visible label, shown before the control. */
  label: string;
  value: T;
  options: ReadonlyArray<Option<T>>;
  onChange: (value: T) => void;
  /** "inline" puts the label beside the control, for filter bars; "stacked" above it, for forms. */
  layout?: "inline" | "stacked";
};

/**
 * A select. In browsers that support customizable selects the open list is drawn in the
 * design; elsewhere the platform list opens. Keyboard and screen-reader behaviour stay native.
 */
export function Select<T extends string>({
  label,
  value,
  options,
  onChange,
  layout = "inline",
}: SelectProps<T>) {
  const id = useId();
  return (
    <div className={`${styles.field} ${styles[layout]}`}>
      <label htmlFor={id} className={styles.label}>
        {label}
      </label>
      <span className={styles.selectWrap}>
        <select
          id={id}
          className={styles.select}
          value={value}
          onChange={(event) => onChange(event.target.value as T)}
        >
          {options.map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </select>
        <Icon name="chevronDown" className={styles.chevron} />
      </span>
    </div>
  );
}

type SearchFieldProps = {
  /** Accessible name; the placeholder only hints at what can be searched. */
  label: string;
  value: string;
  placeholder: string;
  onChange: (value: string) => void;
};

/** A search box with its icon, for filtering a list. */
export function SearchField({ label, value, placeholder, onChange }: SearchFieldProps) {
  return (
    <label className={styles.search}>
      <Icon name="search" />
      <span className="visually-hidden">{label}</span>
      <input
        type="search"
        value={value}
        placeholder={placeholder}
        onChange={(event) => onChange(event.target.value)}
      />
    </label>
  );
}
