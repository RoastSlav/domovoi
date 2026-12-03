/**
 * The form for a new webhook: its name (which becomes its address), the payload format, how
 * requests prove they are genuine and the secret, and for Alertmanager the label naming the
 * host. A strong secret can be made here, so nobody has to invent one.
 */
import { useId, useState } from "react";
import { Select } from "../../ui/fields";
import { Button } from "../../ui/kit";
import { CopyButton } from "../../ui/CopyButton";
import type { Json } from "./model";
import styles from "./Settings.module.css";

const NAME = /^[a-z0-9_-]{1,64}$/;

function strongSecret(): string {
  const bytes = new Uint8Array(24);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

/** The form. `onAdd` gets the name and the webhook as it goes into the settings. */
export function WebhookForm({
  taken,
  onAdd,
  onCancel,
}: {
  taken: readonly string[];
  onAdd: (name: string, hook: Json) => void;
  onCancel: () => void;
}) {
  const id = useId();
  const [name, setName] = useState("");
  const [kind, setKind] = useState("generic");
  const [auth, setAuth] = useState("bearer");
  const [secret, setSecret] = useState("");
  const [host, setHost] = useState("");
  const [label, setLabel] = useState("");
  const clean = name.trim().toLowerCase();
  const problem = !clean
    ? undefined
    : !NAME.test(clean)
      ? "Use lowercase letters, digits, - and _ (at most 64)."
      : taken.includes(clean)
        ? "A webhook already has this name."
        : undefined;
  const why = !clean
    ? "Name it first."
    : problem
      ? problem
      : !secret
        ? "Set its secret."
        : undefined;

  const add = () => {
    const hook: Record<string, Json> = { kind, auth, secret: { set: secret } };
    if (host.trim()) hook.default_host = host.trim();
    if (kind === "alertmanager" && label.trim()) hook.host_label = label.trim();
    onAdd(clean, hook);
    setName("");
    setSecret("");
    setHost("");
    setLabel("");
  };

  return (
    <form
      className={styles.addForm}
      onSubmit={(e) => {
        e.preventDefault();
        if (!why) add();
      }}
    >
      <div className={styles.field}>
        <label htmlFor={`${id}-name`} className={styles.label}>
          Name
        </label>
        <input
          id={`${id}-name`}
          value={name}
          placeholder="alertmanager"
          aria-invalid={problem ? true : undefined}
          aria-describedby={`${id}-name-hint`}
          onChange={(e) => setName(e.target.value)}
        />
        <small id={`${id}-name-hint`} className={problem ? styles.problem : undefined}>
          {problem ?? `Its address ends in /hooks/${clean || "name"}.`}
        </small>
      </div>
      <Select
        label="Format"
        layout="form"
        value={kind}
        onChange={setKind}
        options={[
          { value: "generic", label: "Generic JSON" },
          { value: "alertmanager", label: "Alertmanager" },
          { value: "uptime_kuma", label: "Uptime Kuma" },
        ]}
      />
      <Select
        label="Proof"
        layout="form"
        value={auth}
        onChange={setAuth}
        options={[
          { value: "bearer", label: "Bearer token" },
          { value: "hmac", label: "Signed body (HMAC)" },
        ]}
      />
      <div className={`${styles.field} ${styles.wide}`}>
        <label htmlFor={`${id}-secret`} className={styles.label}>
          {auth === "hmac" ? "Signing key" : "Token"}
        </label>
        <span className={styles.inputRow}>
          <input
            id={`${id}-secret`}
            type="text"
            autoComplete="off"
            spellCheck={false}
            className={styles.mono}
            value={secret}
            onChange={(e) => setSecret(e.target.value)}
          />
          <Button variant="link" onClick={() => setSecret(strongSecret())}>
            Make one
          </Button>
          {secret && <CopyButton text={secret} variant="link" />}
        </span>
        <small>Copy it into the other tool now: once saved, the hub never shows it again.</small>
      </div>
      <div className={styles.field}>
        <label htmlFor={`${id}-host`} className={styles.label}>
          Host when the alert names none
        </label>
        <input id={`${id}-host`} value={host} onChange={(e) => setHost(e.target.value)} />
      </div>
      {kind === "alertmanager" && (
        <div className={styles.field}>
          <label htmlFor={`${id}-label`} className={styles.label}>
            Label naming the host
          </label>
          <input
            id={`${id}-label`}
            value={label}
            placeholder="host, then instance"
            onChange={(e) => setLabel(e.target.value)}
          />
        </div>
      )}
      <div className={`${styles.formActions} ${styles.wide}`}>
        <Button variant="link" onClick={onCancel}>
          Not now
        </Button>
        <Button type="submit" icon="plus" disabledReason={why}>
          Add it to the changes
        </Button>
      </div>
    </form>
  );
}
