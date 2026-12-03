/**
 * Network probes the hub runs itself: one row each (what it checks, on behalf of which host, how
 * often). The list is saved as a whole, so adding or removing one changes the list until saved;
 * Undo puts the saved list back.
 */
import { useId, useState } from "react";
import { Collapse } from "../../ui/Collapse";
import { Select } from "../../ui/fields";
import { Button, Tag } from "../../ui/kit";
import { EmptyState } from "../../ui/states";
import { useSettingsState } from "./context";
import { lockedBy, originOf, valueAt, type Json } from "./model";
import styles from "./Settings.module.css";

type Probe = {
  kind: string;
  target: string;
  host: string;
  interval?: string;
  expect_status?: number;
};

/** The probe list. */
export function Probes() {
  const state = useSettingsState();
  const [adding, setAdding] = useState(false);
  const saved = (valueAt(state.editable.values, "probes") ?? []) as Probe[];
  const draft = state.drafts.probes as Probe[] | null | undefined;
  const probes = draft === undefined ? saved : (draft ?? []);
  const locked = lockedBy(originOf(state.editable.fields, "probes")) !== null;
  const change = (next: Probe[]) => state.set("probes", next.length ? (next as Json) : null);

  return (
    <div className={styles.extraBlock}>
      {probes.length === 0 ? (
        <EmptyState>No probes. Add one to check an address from the hub.</EmptyState>
      ) : (
        <div className={styles.rows} role="list">
          {probes.map((p, i) => {
            const isNew = !saved.some((s) => JSON.stringify(s) === JSON.stringify(p));
            return (
              <div
                key={`${p.kind}:${p.target}:${i}`}
                role="listitem"
                className={`${styles.row} ${styles.probeRow}`}
                data-tone={isNew ? "blue" : "soft"}
              >
                <span className={styles.rowName}>
                  <Tag tone="soft" outline>
                    {p.kind.toUpperCase()}
                  </Tag>
                  <code>{p.target}</code>
                  {isNew && (
                    <Tag tone="blue" icon="plus">
                      New
                    </Tag>
                  )}
                </span>
                <span className={styles.soft}>
                  for {p.host} · every {p.interval ?? "1m"}
                  {p.expect_status ? ` · expects ${p.expect_status}` : ""}
                </span>
                <span className={styles.rowActions}>
                  {locked ? (
                    <Tag tone="soft" icon="lock">
                      hub.toml
                    </Tag>
                  ) : (
                    <Button
                      size="small"
                      icon="trash"
                      onClick={() => change(probes.filter((_, j) => j !== i))}
                    >
                      Remove
                    </Button>
                  )}
                </span>
              </div>
            );
          })}
        </div>
      )}
      <div className={styles.testActions}>
        {!locked && (
          <Button icon="plus" aria-expanded={adding} onClick={() => setAdding((a) => !a)}>
            Add a probe
          </Button>
        )}
        {draft !== undefined && (
          <Button variant="link" onClick={() => state.undo("probes")}>
            Undo probe changes
          </Button>
        )}
      </div>
      <Collapse open={adding}>
        <ProbeForm
          onCancel={() => setAdding(false)}
          onAdd={(p) => {
            change([...probes, p]);
            setAdding(false);
          }}
        />
      </Collapse>
    </div>
  );
}

function ProbeForm({ onAdd, onCancel }: { onAdd: (p: Probe) => void; onCancel: () => void }) {
  const id = useId();
  const [kind, setKind] = useState("http");
  const [target, setTarget] = useState("");
  const [host, setHost] = useState("");
  const [interval, setInterval] = useState("");
  const [status, setStatus] = useState("200");
  const targetOk =
    kind === "http" ? /^https?:\/\/\S+$/.test(target.trim()) : /^\S+:\d+$/.test(target.trim());
  const why = !target.trim()
    ? "Enter what to check."
    : !targetOk
      ? kind === "http"
        ? "An http or https URL."
        : "host:port, such as nas:22."
      : !host.trim()
        ? "Name the host it reports on."
        : undefined;
  const add = () => {
    const p: Probe = { kind, target: target.trim(), host: host.trim() };
    if (interval.trim()) p.interval = interval.trim();
    if (kind === "http") p.expect_status = Number(status) || 200;
    onAdd(p);
    setTarget("");
  };
  return (
    <form
      className={styles.addForm}
      onSubmit={(e) => {
        e.preventDefault();
        if (!why) add();
      }}
    >
      <Segmented kind={kind} onKind={setKind} />
      <div className={`${styles.field} ${styles.wide}`}>
        <label htmlFor={`${id}-t`} className={styles.label}>
          {kind === "http" ? "URL" : "Address and port"}
        </label>
        <input
          id={`${id}-t`}
          value={target}
          className={styles.mono}
          placeholder={kind === "http" ? "https://nas.lan:5001" : "nas.lan:22"}
          onChange={(e) => setTarget(e.target.value)}
        />
      </div>
      <div className={styles.field}>
        <label htmlFor={`${id}-h`} className={styles.label}>
          Reports on host
        </label>
        <input id={`${id}-h`} value={host} onChange={(e) => setHost(e.target.value)} />
      </div>
      <div className={styles.field}>
        <label htmlFor={`${id}-i`} className={styles.label}>
          Every
        </label>
        <input
          id={`${id}-i`}
          value={interval}
          placeholder="1m"
          onChange={(e) => setInterval(e.target.value)}
        />
      </div>
      {kind === "http" && (
        <div className={styles.field}>
          <label htmlFor={`${id}-s`} className={styles.label}>
            Healthy status
          </label>
          <input
            id={`${id}-s`}
            inputMode="numeric"
            value={status}
            onChange={(e) => setStatus(e.target.value)}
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

function Segmented({ kind, onKind }: { kind: string; onKind: (k: string) => void }) {
  return (
    <Select
      label="Checks"
      layout="form"
      value={kind}
      onChange={onKind}
      options={[
        { value: "http", label: "A web address (HTTP)" },
        { value: "tcp", label: "An open port (TCP)" },
      ]}
    />
  );
}
