/** A host's checks and its container runtime, each with who set it and a way to change it. */
import { useState } from "react";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Segmented } from "../../ui/fields";
import { Button, Panel, SectionHeading, StatusText } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { Result } from "../incidents/Result";
import { duration } from "../operations/OperationHeader";
import { CheckEditor } from "./CheckEditor";
import { useChecks, useDocker, useHostCommands } from "./queries";
import styles from "./HostPage.module.css";

type Check = Schemas["HostCheckDto"];
type Settings = Schemas["CheckSettingsDto"];

function Docker({ name }: { name: string }) {
  const docker = useDocker(name);
  const { saveDocker } = useHostCommands(name);
  if (docker.isPending) return <Loading label="Reading the container runtime" delay={300} />;
  if (docker.isError)
    return <LoadError error={docker.error} onRetry={() => void docker.refetch()} />;
  const d = docker.data;
  const value = d.choice === null || d.choice === undefined ? "agent" : d.choice ? "on" : "off";
  return (
    <section aria-labelledby="docker-title">
      <SectionHeading id="docker-title">Containers</SectionHeading>
      <Panel className={styles.card}>
        <p>
          {d.enabled ? (
            <StatusText tone="sage" icon="ok">
              {d.engine || "Container engine"} is watched
            </StatusText>
          ) : (
            <StatusText tone="soft" icon="close">
              Container checks are off
            </StatusText>
          )}
          {d.problem && <span className={styles.soft}> · {d.problem}</span>}
        </p>
        {d.locked ? (
          <p className={styles.soft}>
            agent.toml on the host fixes this with [docker] enabled; change it there.
          </p>
        ) : (
          <Segmented
            label="Watch containers"
            value={value}
            onChange={(v) => saveDocker.mutate(v === "agent" ? null : v === "on")}
            options={[
              { value: "on", label: "On" },
              { value: "off", label: "Off" },
              { value: "agent", label: "Let the agent decide" },
            ]}
          />
        )}
        <Result
          of={saveDocker}
          success={
            d.connected
              ? "Saved and sent to the agent."
              : "Saved; the agent gets it when it connects."
          }
        />
      </Panel>
    </section>
  );
}

/** "every 5 min · warning 85, critical 95" for a check's effective settings. */
function summary(check: Check): string {
  const s: Settings = {
    ...(check.reported ?? { thresholds: {} }),
    ...(check.overrides ?? {}),
  } as Settings;
  const thresholds = {
    ...(check.reported?.thresholds ?? {}),
    ...(check.overrides?.thresholds ?? {}),
  };
  const parts = [] as string[];
  if (s.interval_seconds) parts.push(`every ${duration(s.interval_seconds)}`);
  const nums = Object.entries(thresholds).filter(([, v]) => typeof v === "number");
  if (nums.length) parts.push(nums.map(([k, v]) => `${k.replaceAll("_", " ")} ${v}`).join(", "));
  return parts.join(" · ") || "Default settings";
}

/** The Checks tab. */
export function ChecksTab({ name }: { name: string }) {
  const checks = useChecks(name);
  const { saveChecks } = useHostCommands(name);
  const [editing, setEditing] = useState<string | null>(null);
  // The editor last opened stays drawn while it closes, so closing glides too.
  const [lastEditing, setLastEditing] = useState<string | null>(null);
  if (editing && editing !== lastEditing) setLastEditing(editing);

  if (checks.isPending) return <Loading label="Reading the checks" />;
  if (checks.isError)
    return <LoadError error={checks.error} onRetry={() => void checks.refetch()} />;
  const data = checks.data;
  const overrides = Object.fromEntries(
    data.checks.filter((c) => c.overrides).map((c) => [c.key, c.overrides as Settings]),
  );
  const save = (key: string, settings: Settings | null) => {
    const next = { ...overrides };
    if (settings) next[key] = settings;
    else delete next[key];
    saveChecks.mutate(next, { onSuccess: () => setEditing(null) });
  };

  return (
    <div className={styles.tabBody}>
      <Docker name={name} />
      <section aria-labelledby="checks-title">
        <SectionHeading
          id="checks-title"
          note={data.connected ? undefined : "agent offline: showing saved overrides"}
        >
          Checks
        </SectionHeading>
        {data.refused.length > 0 && (
          <Panel level={2} className={styles.card} role="alert">
            <b>The agent refused some of your settings:</b>
            <ul className={styles.list}>
              {data.refused.map((r) => (
                <li key={r}>{r}</li>
              ))}
            </ul>
          </Panel>
        )}
        <Panel className={styles.card}>
          {data.checks.length === 0 ? (
            <EmptyState>No checks reported yet.</EmptyState>
          ) : (
            <ul className={styles.checks}>
              {data.checks.map((check) => {
                const on = check.overrides?.enabled ?? check.reported?.enabled ?? true;
                return (
                  <li key={check.key}>
                    <div className={styles.checkRow}>
                      <code>{check.key}</code>
                      <StatusText tone={on ? "sage" : "soft"} icon={on ? "ok" : "close"}>
                        {on ? "On" : "Off"}
                      </StatusText>
                      <span className={styles.soft}>{summary(check)}</span>
                      {check.overrides && <span className={styles.badge}>Your override</span>}
                      <Button
                        variant="link"
                        aria-expanded={editing === check.key}
                        onClick={() => setEditing(editing === check.key ? null : check.key)}
                      >
                        {editing === check.key ? "Close" : "Edit"}
                      </Button>
                    </div>
                    <Collapse open={editing === check.key}>
                      {lastEditing === check.key && (
                        <CheckEditor
                          key={editing === check.key ? "open" : "closing"}
                          name={check.key}
                          reported={check.reported}
                          override={check.overrides}
                          pending={saveChecks.isPending}
                          onSave={(s) => save(check.key, s)}
                          onReset={() => save(check.key, null)}
                          onCancel={() => setEditing(null)}
                        />
                      )}
                    </Collapse>
                  </li>
                );
              })}
            </ul>
          )}
          <Result
            of={saveChecks}
            success={
              data.connected
                ? "Saved and sent to the agent."
                : "Saved; the agent gets it when it connects."
            }
          />
        </Panel>
      </section>
    </div>
  );
}
