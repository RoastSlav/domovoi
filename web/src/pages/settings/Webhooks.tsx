/**
 * Inbound webhooks: one row per source on a shared grid (name, format and proof, the address to
 * paste into the other tool), with new and removed ones marked until they are saved. Removing
 * is only an unsaved change, so it offers Undo rather than a confirm. Adding opens a short form
 * in place.
 */
import { useState } from "react";
import { Collapse } from "../../ui/Collapse";
import { CopyButton } from "../../ui/CopyButton";
import { Button, Tag } from "../../ui/kit";
import { EmptyState } from "../../ui/states";
import { useSettingsState } from "./context";
import { lockedBy, originOf, valueAt, type Json } from "./model";
import { WebhookForm } from "./WebhookForm";
import styles from "./Settings.module.css";

const FORMATS: Record<string, string> = {
  generic: "Generic JSON",
  alertmanager: "Alertmanager",
  uptime_kuma: "Uptime Kuma",
};

type Hook = { kind?: string; auth?: string; default_host?: string; secret?: Json };

/** The webhook list. */
export function Webhooks() {
  const state = useSettingsState();
  const [adding, setAdding] = useState(false);
  const saved = (valueAt(state.editable.values, "webhooks") ?? {}) as Record<string, Hook>;
  const drafted = Object.entries(state.drafts)
    .filter(([p]) => p.startsWith("webhooks."))
    .map(([p, v]) => [p.slice("webhooks.".length), v] as const);
  const names = [...new Set([...Object.keys(saved), ...drafted.map(([n]) => n)])].sort();
  const base = (state.summary.hub.public_url ?? window.location.origin).replace(/\/$/, "");

  return (
    <div className={styles.extraBlock}>
      {names.length === 0 ? (
        <EmptyState>
          No webhooks yet. Add one for each tool that should raise incidents here.
        </EmptyState>
      ) : (
        <div className={styles.rows} role="list">
          {names.map((name) => {
            const path = `webhooks.${name}`;
            const draft = state.drafts[path];
            const removed = draft === null;
            const isNew = !(name in saved);
            const hook = ((isNew ? draft : saved[name]) ?? {}) as Hook;
            const locked = lockedBy(originOf(state.editable.fields, path)) !== null;
            const url = `${base}/hooks/${name}`;
            return (
              <div
                key={name}
                role="listitem"
                className={`${styles.row} ${styles.hookRow}`}
                data-tone={removed ? "ochre" : isNew ? "blue" : "soft"}
              >
                <span className={styles.rowName}>
                  <code>{name}</code>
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
                </span>
                <span className={styles.soft}>
                  {FORMATS[hook.kind ?? ""] ?? hook.kind} ·{" "}
                  {hook.auth === "hmac" ? "signed (HMAC)" : "bearer token"}
                  {hook.default_host ? ` · host ${hook.default_host}` : ""}
                </span>
                <span className={styles.address}>
                  <code>{url}</code>
                  <CopyButton text={url} variant="link" />
                </span>
                <span className={styles.rowActions}>
                  {locked ? (
                    <Tag tone="soft" icon="lock">
                      hub.toml
                    </Tag>
                  ) : draft !== undefined ? (
                    <Button size="small" variant="link" onClick={() => state.undo(path)}>
                      Undo
                    </Button>
                  ) : (
                    <Button size="small" icon="trash" onClick={() => state.set(path, null)}>
                      Remove
                    </Button>
                  )}
                </span>
              </div>
            );
          })}
        </div>
      )}
      <div>
        <Button icon="plus" aria-expanded={adding} onClick={() => setAdding((a) => !a)}>
          Add a webhook
        </Button>
      </div>
      <Collapse open={adding}>
        <WebhookForm
          taken={names}
          onCancel={() => setAdding(false)}
          onAdd={(name, hook) => {
            state.set(`webhooks.${name}`, hook);
            setAdding(false);
          }}
        />
      </Collapse>
    </div>
  );
}
