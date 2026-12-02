/**
 * What every package decision asks for: the package name typed out and the password, every time.
 * The hub checks both; these fields only keep the button closed until both are there.
 */
import { useId } from "react";
import styles from "./Packages.module.css";

/** What the person has entered. */
export type Entered = { typed: string; password: string };

/** Nothing entered yet. */
export const EMPTY: Entered = { typed: "", password: "" };

/** Why the decision cannot be sent yet, or nothing when it can. */
export function confirmMissing(name: string, entered: Entered): string | undefined {
  if (entered.typed !== name) return `Type ${name} to confirm.`;
  if (!entered.password) return "Enter your password.";
  return undefined;
}

/** The two fields, with a quiet line under the password saying why it is asked. */
export function ConfirmFields({
  name,
  entered,
  onChange,
  why,
}: {
  name: string;
  entered: Entered;
  onChange: (next: Entered) => void;
  why: string;
}) {
  const id = useId();
  return (
    <div className={styles.confirm}>
      <div className={styles.field}>
        <label htmlFor={`${id}-typed`}>
          Type <code className={styles.expect}>{name}</code> to confirm
        </label>
        <input
          id={`${id}-typed`}
          value={entered.typed}
          autoComplete="off"
          spellCheck={false}
          onChange={(e) => onChange({ ...entered, typed: e.target.value })}
        />
      </div>
      <div className={styles.field}>
        <label htmlFor={`${id}-password`}>Your password</label>
        <input
          id={`${id}-password`}
          type="password"
          autoComplete="current-password"
          value={entered.password}
          aria-describedby={`${id}-why`}
          onChange={(e) => onChange({ ...entered, password: e.target.value })}
        />
        <small id={`${id}-why`}>{why}</small>
      </div>
    </div>
  );
}
