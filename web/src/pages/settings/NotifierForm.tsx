/**
 * The form for a new outgoing webhook: its name, the address it posts to, how requests prove
 * they come from this hub and the secret, the lowest severity it is sent and how long a request
 * may take. The address and the secret are never shown again once saved.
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
export function NotifierForm({
  taken,
  onAdd,
  onCancel,
}: {
  taken: readonly string[];
  onAdd: (name: string, notifier: Json) => void;
  onCancel: () => void;
}) {
  const id = useId();
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [auth, setAuth] = useState("bearer");
  const [secret, setSecret] = useState("");
  const [severity, setSeverity] = useState("info");
  const [timeout, setTimeout] = useState("15s");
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
      : !/^https?:\/\/\S+$/.test(url.trim())
        ? "Give the address it posts to."
        : auth !== "none" && !secret
          ? "Set its secret."
          : undefined;

  const add = () => {
    const n: Record<string, Json> = {
      url: { set: url.trim() },
      auth,
      enabled: true,
      timeout: timeout.trim() || "15s",
    };
    if (auth !== "none") n.secret = { set: secret };
    if (severity !== "info") n.min_severity = severity;
    onAdd(clean, n);
    setName("");
    setUrl("");
    setSecret("");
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
          placeholder="ntfy"
          aria-invalid={problem ? true : undefined}
          aria-describedby={`${id}-name-hint`}
          onChange={(e) => setName(e.target.value)}
        />
        <small id={`${id}-name-hint`} className={problem ? styles.problem : undefined}>
          {problem ?? "Only for you: it names the webhook in lists and the audit."}
        </small>
      </div>
      <Select
        label="Proof"
        layout="form"
        value={auth}
        onChange={setAuth}
        options={[
          { value: "bearer", label: "Bearer token" },
          { value: "hmac", label: "Signed body (HMAC)" },
          { value: "none", label: "None" },
        ]}
      />
      <Select
        label="Send"
        layout="form"
        value={severity}
        onChange={setSeverity}
        options={[
          { value: "info", label: "Everything" },
          { value: "warning", label: "Warnings and up" },
          { value: "critical", label: "Critical only" },
        ]}
      />
      <div className={`${styles.field} ${styles.wide}`}>
        <label htmlFor={`${id}-url`} className={styles.label}>
          Address
        </label>
        <input
          id={`${id}-url`}
          type="url"
          autoComplete="off"
          spellCheck={false}
          className={styles.mono}
          value={url}
          placeholder="https://ntfy.example/domovoi"
          onChange={(e) => setUrl(e.target.value)}
        />
        <small>It often holds a token, so it is never shown once saved.</small>
      </div>
      {auth !== "none" && (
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
            <Button icon="key" onClick={() => setSecret(strongSecret())}>
              Make one
            </Button>
            {secret && <CopyButton text={secret} />}
          </span>
          <small>Copy it into the other tool now: once saved, the hub never shows it again.</small>
        </div>
      )}
      <div className={styles.field}>
        <label htmlFor={`${id}-timeout`} className={styles.label}>
          Give up after
        </label>
        <input id={`${id}-timeout`} value={timeout} onChange={(e) => setTimeout(e.target.value)} />
      </div>
      <div className={`${styles.formActions} ${styles.wide}`}>
        <Button onClick={onCancel}>Not now</Button>
        <Button type="submit" icon="plus" disabledReason={why}>
          Add it to the changes
        </Button>
      </div>
    </form>
  );
}
