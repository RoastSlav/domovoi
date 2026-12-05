/**
 * Outgoing notifiers (`[notifiers.<name>]`, JSON webhooks and Matrix rooms): one row per notifier
 * on a shared grid (name and kind, how it signs or which room, and what it sends, whether its
 * address and secret or access token are saved, a test), with new and removed ones marked until
 * they are saved. The address, secret and token are write-only: a row says only whether they are
 * saved. Removing is an unsaved change, so it offers Undo; saving asks for
 * the password. Adding opens a short form in place.
 */
import { useState } from "react";
import { Collapse } from "../../ui/Collapse";
import { Button, StatusText, Tag } from "../../ui/kit";
import { EmptyState, describeError } from "../../ui/states";
import { useSettingsState } from "./context";
import { lockedBy, originOf, patchOf, valueAt, type Drafts, type Json } from "./model";
import { PasswordConfirm } from "../policy/PasswordConfirm";
import { NotifierForm } from "./NotifierForm";
import { useNotifierTest } from "./queries";
import { secretIsSet } from "./SecretControl";
import styles from "./Settings.module.css";

const AUTH: Record<string, string> = {
  none: "no proof",
  bearer: "bearer token",
  hmac: "signed (HMAC)",
};

const SEVERITY: Record<string, string> = {
  info: "everything",
  warning: "warnings and up",
  critical: "critical only",
};

type Notifier = {
  kind?: string;
  homeserver?: string;
  access_token?: Json;
  room_id?: string;
  url?: Json;
  auth?: string;
  secret?: Json;
  enabled?: boolean;
  min_severity?: string | null;
  timeout?: string;
};

/** The notifier list. */
export function Notifiers() {
  const state = useSettingsState();
  const [adding, setAdding] = useState(false);
  const saved = (valueAt(state.editable.values, "notifiers") ?? {}) as Record<string, Notifier>;
  const drafted = Object.entries(state.drafts)
    .filter(([p]) => p.startsWith("notifiers."))
    .map(([p]) => p.slice("notifiers.".length).split(".")[0] ?? "")
    .filter((n) => n !== "");
  const names = [...new Set([...Object.keys(saved), ...drafted])].sort();

  return (
    <div className={styles.extraBlock}>
      {names.length === 0 ? (
        <EmptyState>
          No notifiers yet. Add a webhook to send incidents to another tool, such as ntfy or Home
          Assistant, or a Matrix room to post them there.
        </EmptyState>
      ) : (
        <div className={styles.rows} role="list">
          {names.map((name) => (
            <NotifierRow key={name} name={name} saved={saved[name]} />
          ))}
        </div>
      )}
      <div>
        <Button icon="plus" aria-expanded={adding} onClick={() => setAdding((a) => !a)}>
          Add a notifier
        </Button>
      </div>
      <Collapse open={adding}>
        <NotifierForm
          taken={names}
          onCancel={() => setAdding(false)}
          onAdd={(name, notifier) => {
            state.set(`notifiers.${name}`, notifier);
            setAdding(false);
          }}
        />
      </Collapse>
    </div>
  );
}

function NotifierRow({ name, saved }: { name: string; saved: Notifier | undefined }) {
  const state = useSettingsState();
  const test = useNotifierTest(name);
  const path = `notifiers.${name}`;
  const draft = state.drafts[path];
  const removed = draft === null;
  const isNew = saved === undefined;
  const n = ((isNew ? draft : saved) ?? {}) as Notifier;
  const locked = lockedBy(originOf(state.editable.fields, path)) !== null;
  const mine: Drafts = Object.fromEntries(
    Object.entries(state.drafts).filter(([p]) => p === path || p.startsWith(`${path}.`)),
  );
  const enabledPath = `${path}.enabled`;
  const enabled = (state.drafts[enabledPath] ?? n.enabled ?? true) as boolean;
  const matrix = n.kind === "matrix";
  const urlSet = secretIsSet(n.url);
  const secretSet = secretIsSet(n.secret);
  const tokenSet = secretIsSet(n.access_token);

  return (
    <div
      role="listitem"
      className={`${styles.row} ${styles.notifierRow}`}
      data-tone={removed ? "ochre" : isNew ? "blue" : "soft"}
    >
      <span className={styles.rowName}>
        <code>{name}</code>
        <Tag tone="soft" outline>
          {matrix ? "Matrix" : "Webhook"}
        </Tag>
        {isNew && (
          <Tag tone="blue" icon="plus">
            New
          </Tag>
        )}
        {removed && (
          <Tag tone="ochre" icon="trash">
            Will be removed
          </Tag>
        )}
        {!enabled && !removed && (
          <Tag tone="soft" icon="pause">
            Off
          </Tag>
        )}
      </span>
      <span className={styles.soft}>
        {matrix ? (
          <>
            room <code>{n.room_id}</code>
          </>
        ) : (
          (AUTH[n.auth ?? "none"] ?? n.auth)
        )}{" "}
        · {SEVERITY[n.min_severity ?? "info"]} · within {n.timeout ?? "15s"}
      </span>
      <span className={styles.soft}>
        {isNew ? (
          "Not saved yet"
        ) : (
          <>
            {matrix ? (
              <>Access token {tokenSet ? "saved" : "not set"}</>
            ) : (
              <>
                Address {urlSet ? "saved" : "not set"}
                {n.auth !== "none" && <> · secret {secretSet ? "saved" : "not set"}</>}
              </>
            )}
          </>
        )}
      </span>
      <span className={styles.rowActions}>
        {!removed &&
          (Object.keys(mine).length > 0 ? (
            <PasswordConfirm
              small
              label="Test"
              icon="send"
              question="Send a test with the unsaved values?"
              why={
                matrix
                  ? "The test posts to the homeserver you entered, from the hub."
                  : "The test posts to the address you entered, from the hub."
              }
              confirm="Send the test"
              disabledReason={test.isPending ? "Testing…" : undefined}
              onConfirm={(password) => test.mutate({ changes: patchOf(mine), password })}
            />
          ) : (
            <Button
              size="small"
              icon="send"
              onClick={() => test.mutate({ changes: {} })}
              disabledReason={test.isPending ? "Testing…" : undefined}
            >
              {test.isPending ? "Testing…" : "Test"}
            </Button>
          ))}
        {locked ? (
          <Tag tone="soft" icon="lock">
            hub.toml
          </Tag>
        ) : draft !== undefined ? (
          <Button size="small" icon="undo" onClick={() => state.undo(path)}>
            Undo
          </Button>
        ) : (
          <>
            <Button
              size="small"
              icon={enabled ? "pause" : "play"}
              onClick={() => state.set(enabledPath, !enabled)}
            >
              {enabled ? "Turn off" : "Turn on"}
            </Button>
            <Button size="small" icon="trash" onClick={() => state.set(path, null)}>
              Remove
            </Button>
          </>
        )}
      </span>
      {(test.isError || test.data) && (
        <span role="status" className={styles.notifierResult}>
          {test.isError && (
            <StatusText tone="red" icon="alert">
              {describeError(test.error)}
            </StatusText>
          )}
          {test.data && (
            <StatusText tone={test.data.ok ? "sage" : "red"} icon={test.data.ok ? "ok" : "alert"}>
              {test.data.message} · {test.data.latency_ms} ms
            </StatusText>
          )}
        </span>
      )}
    </div>
  );
}
