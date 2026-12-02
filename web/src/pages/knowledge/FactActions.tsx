/**
 * The small decisions on a fact or link: withdrawing it (a confirm hanging from its button), and
 * accepting or re-checking it, which asks for the password only for a safety fact (a trusted
 * network or a management path); the hub checks the password, these only collect it.
 */
import { useId, useState } from "react";
import type { IconName } from "../../ui/icons";
import { Hanging } from "../../ui/Hanging";
import { Button } from "../../ui/kit";
import styles from "./Knowledge.module.css";

/** A withdraw (or forget) confirm: what goes, what that means, and the final button. */
export function Withdraw({
  label,
  question,
  why,
  confirm,
  onConfirm,
  disabledReason,
  small = false,
  icon,
}: {
  label: string;
  icon?: IconName;
  question: string;
  why: string;
  confirm: string;
  onConfirm: () => void;
  disabledReason?: string;
  /** A small button, for a row of a dense list. */
  small?: boolean;
}) {
  return (
    <Hanging
      label={label}
      icon={icon}
      cardLabel={`Confirm: ${question}`}
      disabledReason={disabledReason}
      small={small}
    >
      {(close) => (
        <>
          <p className={styles.hangTitle}>{question}</p>
          <p className={styles.soft}>{why}</p>
          <div className={styles.hangActions}>
            <Button variant="link" onClick={close}>
              Keep it
            </Button>
            <Button
              variant="danger"
              onClick={() => {
                onConfirm();
                close();
              }}
            >
              {confirm}
            </Button>
          </div>
        </>
      )}
    </Hanging>
  );
}

/**
 * A fact decision. Without a password it is one plain button; with one it hangs a card that
 * asks for it and says why.
 */
export function FactDecision({
  label,
  icon,
  password,
  question,
  onConfirm,
  disabledReason,
}: {
  label: string;
  icon?: IconName;
  password: boolean;
  question: string;
  onConfirm: (password: string | undefined) => void;
  disabledReason?: string;
}) {
  const id = useId();
  const [entered, setEntered] = useState("");
  if (!password) {
    return (
      <Button icon={icon} onClick={() => onConfirm(undefined)} disabledReason={disabledReason}>
        {label}
      </Button>
    );
  }
  return (
    <Hanging label={`${label}…`} icon={icon} cardLabel={question} disabledReason={disabledReason}>
      {(close) => (
        <form
          className={styles.hangForm}
          onSubmit={(event) => {
            event.preventDefault();
            onConfirm(entered);
            setEntered("");
            close();
          }}
        >
          <p className={styles.hangTitle}>{question}</p>
          <div className={styles.field}>
            <label htmlFor={`${id}-password`}>Your password</label>
            <input
              id={`${id}-password`}
              type="password"
              autoComplete="current-password"
              value={entered}
              aria-describedby={`${id}-why`}
              onChange={(e) => setEntered(e.target.value)}
            />
            <small id={`${id}-why`}>
              Containment trusts this fact, so changing it needs your password.
            </small>
          </div>
          <div className={styles.hangActions}>
            <Button variant="link" onClick={close}>
              Not now
            </Button>
            <Button
              type="submit"
              variant="primary"
              disabledReason={entered ? undefined : "Enter your password."}
            >
              {label}
            </Button>
          </div>
        </form>
      )}
    </Hanging>
  );
}
