/**
 * A confirm hanging from its button that asks for the password, for a change that widens what
 * Domovoi may do on its own (resuming, resetting a breaker, touching a locked prohibition). The
 * hub checks the password; this only collects it.
 */
import { useId, useState, type ReactNode } from "react";
import type { IconName } from "../../ui/icons";
import { Hanging } from "../../ui/Hanging";
import { Button } from "../../ui/kit";
import styles from "./Policy.module.css";

/** The button and its card. `onConfirm` gets the password typed. */
export function PasswordConfirm({
  label,
  icon,
  question,
  why,
  confirm,
  danger = false,
  small = false,
  trigger,
  disabledReason,
  onConfirm,
}: {
  label: string;
  icon?: IconName;
  question: string;
  why: ReactNode;
  /** The final button's words. */
  confirm: string;
  danger?: boolean;
  small?: boolean;
  trigger?: "plain" | "link";
  disabledReason?: string;
  onConfirm: (password: string) => void;
}) {
  const id = useId();
  const [entered, setEntered] = useState("");
  return (
    <Hanging
      label={label}
      icon={icon}
      cardLabel={question}
      small={small}
      trigger={trigger}
      danger={danger}
      disabledReason={disabledReason}
    >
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
          <p className={styles.soft}>{why}</p>
          <div className={styles.field}>
            <label htmlFor={`${id}-password`}>Your password</label>
            <input
              id={`${id}-password`}
              type="password"
              autoComplete="current-password"
              value={entered}
              onChange={(e) => setEntered(e.target.value)}
            />
          </div>
          <div className={styles.hangActions}>
            <Button variant="link" onClick={close}>
              Not now
            </Button>
            <Button
              type="submit"
              variant={danger ? "danger" : "primary"}
              disabledReason={entered ? undefined : "Enter your password."}
            >
              {confirm}
            </Button>
          </div>
        </form>
      )}
    </Hanging>
  );
}
