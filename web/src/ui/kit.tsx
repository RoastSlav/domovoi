/** The basic parts every page is built from. Feature code uses these instead of raw elements. */
import type { ButtonHTMLAttributes, ReactNode } from "react";
import { Icon, type IconName } from "./icons";
import type { Tone } from "./Stitch";
import styles from "./kit.module.css";

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  /**
   * primary: the one main action of an area; plain: everything else; link: inline text action;
   * danger: an action that destroys something, never drawn as the inviting primary.
   */
  variant?: "primary" | "plain" | "link" | "danger";
  /** small: 28px, for an action repeated on every row of a dense list. */
  size?: "regular" | "small";
  icon?: IconName;
  /** Why the button cannot be used right now; shown as its description and disables it. */
  disabledReason?: string;
};

/** A button in one of three weights. A disabled button always says why. */
export function Button({
  variant = "plain",
  size = "regular",
  icon,
  disabledReason,
  children,
  className,
  ...rest
}: ButtonProps) {
  const disabled = rest.disabled || Boolean(disabledReason);
  return (
    <button
      type="button"
      {...rest}
      disabled={disabled}
      aria-description={disabledReason}
      className={[styles.button, styles[variant], size === "small" && styles.small, className]
        .filter(Boolean)
        .join(" ")}
    >
      {icon && <Icon name={icon} />}
      {children}
    </button>
  );
}

/**
 * A button with no look of its own, for a whole row or tile that the page styles itself, such
 * as a step in a timeline. It keeps the button's keyboard behaviour and says why when disabled.
 */
export function RowButton({
  disabledReason,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & {
  disabledReason?: string;
}) {
  return (
    <button
      type="button"
      {...rest}
      disabled={rest.disabled || Boolean(disabledReason)}
      aria-description={disabledReason}
    />
  );
}

/** A small label for a state, always a word with an icon and a tone. */
export function Tag({
  tone,
  icon,
  children,
  outline,
}: {
  tone: Tone;
  icon?: IconName;
  children: ReactNode;
  outline?: boolean;
}) {
  return (
    <span className={`${styles.tag} ${styles[`t_${tone}`]} ${outline ? styles.outline : ""}`}>
      {icon && <Icon name={icon} size={outline ? 11 : 13} />}
      {children}
    </span>
  );
}

/** Coloured status text with its icon, for table cells and rows. */
export function StatusText({
  tone,
  icon,
  children,
}: {
  tone: Tone;
  icon: IconName;
  children: ReactNode;
}) {
  return (
    <span className={`${styles.status} ${styles[`s_${tone}`]}`}>
      <Icon name={icon} />
      {children}
    </span>
  );
}

/** A section heading with its short stitched underline and an optional quiet note. */
export function SectionHeading({
  children,
  note,
  id,
}: {
  children: ReactNode;
  note?: ReactNode;
  id?: string;
}) {
  return (
    <h2 className={styles.heading} id={id}>
      {children}
      {note && <small>{note}</small>}
    </h2>
  );
}

/** A surface at depth level 1, or level 2 for what needs the owner. */
export function Panel({
  children,
  level = 1,
  className,
  as: As = "div",
  ...rest
}: {
  children: ReactNode;
  level?: 1 | 2;
  className?: string;
  as?: "div" | "section" | "aside" | "ul" | "ol";
} & React.HTMLAttributes<HTMLElement>) {
  return (
    <As
      className={`${styles.panel} ${level === 2 ? styles.level2 : ""} ${className ?? ""}`}
      {...rest}
    >
      {children}
    </As>
  );
}

/** A keyboard shortcut hint in the UI font. */
export function Kbd({ children }: { children: ReactNode }) {
  return <kbd className={styles.kbd}>{children}</kbd>;
}

/** A small neutral chip naming a host or scope. */
export function Chip({ children, icon }: { children: ReactNode; icon?: IconName }) {
  return (
    <span className={styles.chip}>
      {icon && <Icon name={icon} />}
      {children}
    </span>
  );
}

/** A host name set as a compact neutral label inside a line of text. */
export function HostName({ children }: { children: ReactNode }) {
  return <span className={styles.hostName}>{children}</span>;
}
