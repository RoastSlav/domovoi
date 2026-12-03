/** Form controls for filters and forms: a select and a search field, styled as one family. */
import { useId } from "react";
import { useSlidingIndicator } from "./useSlidingIndicator";
import { Icon, type IconName } from "./icons";
import { optionIconClass } from "./iconMask";
import styles from "./fields.module.css";

/** One choice in a `Select`. */
export type Option<T extends string> = {
  value: T;
  label: string;
  /** Drawn before the words (a host's machine), in the closed control and in the open list. */
  icon?: IconName;
};

type SelectProps<T extends string> = {
  /** Visible label, shown before the control. */
  label: string;
  value: T;
  options: ReadonlyArray<Option<T>>;
  onChange: (value: T) => void;
  /**
   * "inline" puts the label beside the control, for filter bars; "stacked" above it, for a
   * toolbar; "form" above it in a form's label style, the select filling its column.
   */
  layout?: "inline" | "stacked" | "form";
  /** Keeps the label for screen readers only, where a label beside it already shows it. */
  hideLabel?: boolean;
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
  hideLabel = false,
}: SelectProps<T>) {
  const id = useId();
  const lead = options.find((o) => o.value === value)?.icon;
  const withIcons = options.some((o) => o.icon);
  return (
    <div className={`${styles.field} ${styles[layout]}`}>
      <label htmlFor={id} className={hideLabel ? "visually-hidden" : styles.label}>
        {label}
      </label>
      <span className={styles.selectWrap}>
        {lead && <Icon name={lead} className={styles.lead} />}
        <select
          id={id}
          className={`${styles.select} ${lead ? styles.withIcons : ""}`}
          value={value}
          onChange={(event) => onChange(event.target.value as T)}
        >
          {options.map((option) => (
            <option
              key={option.value}
              value={option.value}
              className={
                option.icon
                  ? `${styles.iconOption} ${optionIconClass(option.icon)}`
                  : withIcons
                    ? `${styles.iconOption} ${styles.noIcon}`
                    : undefined
              }
            >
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

type SegmentedProps<T extends string> = {
  /** What the choice is about; the group's accessible name. */
  label: string;
  value: T;
  options: ReadonlyArray<Option<T>>;
  onChange: (value: T) => void;
  /** Keeps the label for screen readers only, where a heading beside it already says it. */
  hideLabel?: boolean;
};

/** A small set of mutually exclusive choices shown side by side, like the incident tabs. */
export function Segmented<T extends string>({
  label,
  value,
  options,
  onChange,
  hideLabel = false,
}: SegmentedProps<T>) {
  const name = useId();
  const track = useSlidingIndicator<HTMLDivElement>("input:checked + span", value);
  return (
    <div className={styles.segmentedField}>
      <span className={hideLabel ? "visually-hidden" : styles.label} id={`${name}-label`}>
        {label}
      </span>
      <div
        ref={track}
        className={styles.segmented}
        role="radiogroup"
        aria-labelledby={`${name}-label`}
      >
        {options.map((option) => (
          <label key={option.value} className={styles.segment}>
            <input
              type="radio"
              name={name}
              value={option.value}
              checked={option.value === value}
              onChange={() => onChange(option.value)}
            />
            <span>{option.label}</span>
          </label>
        ))}
      </div>
    </div>
  );
}

type CheckboxProps = {
  checked: boolean;
  onChange: (checked: boolean) => void;
  /** The choice in a few words. */
  children: React.ReactNode;
  /** One quiet line on what the choice does. */
  description?: React.ReactNode;
  /** Why it cannot be chosen now; disables it. */
  disabledReason?: string;
  /** Disables it without a reason of its own, when the page states the reason once nearby. */
  disabled?: boolean;
};

/** A checkbox drawn in the design, with its label and an optional line of explanation. */
export function Checkbox({
  checked,
  onChange,
  children,
  description,
  disabledReason,
  disabled,
}: CheckboxProps) {
  const off = disabled || Boolean(disabledReason);
  return (
    <label className={styles.checkbox} data-disabled={off ? "" : undefined}>
      <input
        type="checkbox"
        checked={checked}
        disabled={off}
        aria-description={disabledReason}
        onChange={(event) => onChange(event.target.checked)}
      />
      <span className={styles.box} aria-hidden="true">
        <Icon name="check" size={12} />
      </span>
      <span className={styles.checkText}>
        <span>{children}</span>
        {(description || disabledReason) && <small>{disabledReason ?? description}</small>}
      </span>
    </label>
  );
}

type SwitchProps = {
  /** The input's id, so a label elsewhere can point at it. */
  id?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  /** The id of the visible label (a settings row's name). */
  labelledBy?: string;
  /** The id of the line that explains it. */
  describedBy?: string;
  disabled?: boolean;
};

/**
 * An on/off control the size of a text field: a box that says On or Off with a switch at its
 * end. The whole box is the target. Its name comes from a label beside it, like any field.
 */
export function Switch({ id, checked, onChange, labelledBy, describedBy, disabled }: SwitchProps) {
  return (
    <label className={styles.switchBox} data-disabled={disabled ? "" : undefined}>
      <input
        id={id}
        type="checkbox"
        role="switch"
        checked={checked}
        disabled={disabled}
        aria-labelledby={labelledBy}
        aria-describedby={describedBy}
        onChange={(event) => onChange(event.target.checked)}
      />
      <span className={styles.switchState} aria-hidden="true">
        {checked ? "On" : "Off"}
      </span>
      <span className={styles.track} aria-hidden="true">
        <span className={styles.knob} />
      </span>
    </label>
  );
}
