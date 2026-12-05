/** Dismiss an incident as expected, with a reason, optionally turning it into a known condition. */
import { useState, type FormEvent } from "react";
import type { Schemas } from "../../api/client";
import { Button } from "../../ui/kit";
import { isGuardedCheck } from "./tone";
import { Collapse } from "../../ui/Collapse";
import { Checkbox, Segmented } from "../../ui/fields";
import styles from "./Actions.module.css";

/** How long a known condition lasts; 0 means it never expires. */
export const PERIODS = [
  { minutes: 1440, label: "1 day" },
  { minutes: 10_080, label: "7 days" },
  { minutes: 0, label: "Always" },
] as const;

/** The period choice and, for security checks and kernel errors, the password field. */
export function RuleFields({
  check,
  minutes,
  password,
  onMinutes,
  onPassword,
}: {
  check: string;
  minutes: number;
  password: string;
  onMinutes: (minutes: number) => void;
  onPassword: (password: string) => void;
}) {
  return (
    <>
      <Segmented
        label="Treat it as expected for"
        value={String(minutes)}
        onChange={(value) => onMinutes(Number(value))}
        options={PERIODS.map((p) => ({ value: String(p.minutes), label: p.label }))}
      />
      {isGuardedCheck(check) && (
        <label className={styles.field}>
          <span>Your password</span>
          <input
            type="password"
            autoComplete="current-password"
            value={password}
            onChange={(e) => onPassword(e.target.value)}
          />
          <small>
            A known condition for {check} silences a security check, so it needs your password.
          </small>
        </label>
      )}
    </>
  );
}

/** Why a known condition cannot be made for this target, or nothing. */
export function ruleBlocked(target: string | null | undefined): string | undefined {
  return target?.includes("*")
    ? "The target contains *, which a known condition cannot match exactly."
    : undefined;
}

/** The dismiss form; `onDismiss` gets the request body the hub expects. */
export function DismissForm({
  check,
  target,
  pending,
  initialReason = "",
  onDismiss,
  onCancel,
}: {
  check: string;
  target?: string | null;
  pending: boolean;
  /** What the reason starts as: an answer the owner gave already. They can change it. */
  initialReason?: string;
  onDismiss: (body: Schemas["DismissRequest"]) => void;
  onCancel: () => void;
}) {
  const [reason, setReason] = useState(initialReason);
  const [rule, setRule] = useState(false);
  const [minutes, setMinutes] = useState<number>(PERIODS[0].minutes);
  const [password, setPassword] = useState("");
  const blockedRule = ruleBlocked(target);
  const needsPassword = rule && isGuardedCheck(check);

  const missing =
    reason.trim().length === 0
      ? "Write why this is expected."
      : reason.length > 500
        ? "Keep the reason to 500 characters."
        : needsPassword && !password
          ? "Enter your password."
          : undefined;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (missing) {
      return;
    }
    onDismiss({
      reason: reason.trim(),
      ignore_for_minutes: rule ? minutes : null,
      password: needsPassword ? password : null,
    });
  };

  return (
    <form className={styles.form} onSubmit={submit} aria-label="Dismiss as expected">
      <label className={styles.field}>
        <span>Why is this expected?</span>
        <textarea
          rows={2}
          maxLength={500}
          value={reason}
          onChange={(e) => setReason(e.target.value)}
        />
        <small>Kept with the incident and in the audit log.</small>
      </label>
      <Checkbox
        checked={rule}
        onChange={setRule}
        disabledReason={blockedRule}
        description="The same finding on this host and target will not open an incident."
      >
        Also make it a known condition
      </Checkbox>
      <Collapse open={rule}>
        <div className={styles.ruleFields}>
          <RuleFields
            check={check}
            minutes={minutes}
            password={password}
            onMinutes={setMinutes}
            onPassword={setPassword}
          />
        </div>
      </Collapse>
      <div className={styles.formActions}>
        <Button
          type="submit"
          variant="primary"
          icon="ok"
          disabledReason={pending ? "Dismissing…" : missing}
        >
          Dismiss as expected
        </Button>
        <Button variant="link" onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
