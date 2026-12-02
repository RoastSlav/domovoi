/**
 * A host's checks, grouped by what they watch (storage, memory, services, security…), each in
 * plain words with its levels and latest reading, and an editor in place. The container switch
 * sits in the Containers group, since those checks only run while it is on. `?check=` opens and
 * scrolls to one check, so a reading elsewhere can lead straight to its levels.
 */
import { useEffect, useState } from "react";
import { useSearchParams } from "react-router";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Panel } from "../../ui/kit";
import { StitchedTile } from "../../ui/Stitch";
import { LoadError, Loading } from "../../ui/states";
import { Result } from "../incidents/Result";
import { checkInfo, GROUPS } from "./checkCatalog";
import { CheckRow } from "./CheckRow";
import { ContainersSwitch } from "./ContainersSwitch";
import { parseProfile, servicesOf, type ParsedProfile } from "./profile";
import { useChecks, useHost, useHostCommands, useProfile } from "./queries";
import styles from "./Checks.module.css";

type Settings = Schemas["CheckSettingsDto"];
type Fact = Schemas["FactDto"];

/** The latest reading a check's levels apply to, when the host reports one. */
function readingFor(key: string, facts: readonly Fact[], parsed: ParsedProfile | null) {
  const values = (test: (k: string) => boolean) =>
    facts.filter((f) => test(f.key)).map((f) => Number(f.value));
  switch (key) {
    case "temperature.cpu": {
      const [t] = values((k) => k === "temperature.cpu.max_c");
      return t === undefined ? null : { value: t, unit: "°C" };
    }
    case "power.supply": {
      const charges = values((k) => /^power\..+\.capacity_pct$/.test(k));
      return charges.length ? { value: Math.min(...charges), unit: "% charge" } : null;
    }
    case "memory.available": {
      const [m] = values((k) => k === "memory.available_gib");
      return m === undefined ? null : { value: m, unit: "GiB available" };
    }
    case "disk.free": {
      const pcts = (parsed?.vitals.disks ?? []).map((d) => (d.freeGib / d.totalGib) * 100);
      return pcts.length ? { value: Math.min(...pcts), unit: "% free on the fullest disk" } : null;
    }
    default:
      return null;
  }
}

/** The Checks tab. */
export function ChecksTab({ name }: { name: string }) {
  const [params] = useSearchParams();
  const focus = params.get("check");
  const checks = useChecks(name);
  const host = useHost(name);
  const profile = useProfile(name);
  const { saveChecks } = useHostCommands(name);
  const [editing, setEditing] = useState<string | null>(() =>
    focus && focus !== "containers" ? focus : null,
  );
  // The editor last opened stays drawn while it closes, so closing glides too.
  const [lastEditing, setLastEditing] = useState<string | null>(editing);
  if (editing && editing !== lastEditing) setLastEditing(editing);

  const loaded = checks.isSuccess;
  useEffect(() => {
    if (!loaded || !focus) return;
    const target = document.getElementById(
      focus === "containers" ? "group-containers" : `check-${focus}`,
    );
    const reduce = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    // The test DOM has no scrollIntoView.
    target?.scrollIntoView?.({ block: "start", behavior: reduce ? "auto" : "smooth" });
  }, [loaded, focus]);

  if (checks.isPending) return <Loading label="Reading the checks" />;
  if (checks.isError)
    return <LoadError error={checks.error} onRetry={() => void checks.refetch()} />;
  const data = checks.data;
  const parsed = profile.data ? parseProfile(profile.data) : null;
  const facts = host.data?.facts ?? [];
  const mounts = parsed?.vitals.disks.map((d) => d.mount) ?? [];
  const services = servicesOf(parsed);
  const overrides = Object.fromEntries(
    data.checks.filter((c) => c.overrides).map((c) => [c.key, c.overrides as Settings]),
  );
  const save = (key: string, settings: Settings | null) => {
    const next = { ...overrides };
    if (settings) next[key] = settings;
    else delete next[key];
    saveChecks.mutate(next, { onSuccess: () => setEditing(null) });
  };
  const byGroup = GROUPS.map((g) => ({
    ...g,
    items: data.checks.filter((c) => checkInfo(c.key).group === g.id),
  })).filter((g) => g.items.length > 0 || g.id === "containers");

  return (
    <div className={styles.page}>
      {!data.connected && (
        <p className={styles.offline}>
          <Icon name="info" />
          The agent is offline: these are the saved settings. It gets any change when it connects.
        </p>
      )}
      {data.refused.length > 0 && (
        <Panel level={2} className={styles.refused} role="alert">
          <b>The agent refused some of your settings:</b>
          <ul>
            {data.refused.map((r) => (
              <li key={r}>{r}</li>
            ))}
          </ul>
        </Panel>
      )}
      <div aria-live="polite">
        <Result
          of={saveChecks}
          success={
            data.connected
              ? "Saved and sent to the agent."
              : "Saved; the agent gets it when it connects."
          }
        />
      </div>
      {byGroup.map((g) => {
        const off = g.items.filter((c) => !(c.overrides?.enabled ?? c.reported?.enabled ?? true));
        return (
          <Panel as="section" key={g.id} id={`group-${g.id}`} className={styles.group}>
            <header className={styles.groupHead}>
              <StitchedTile
                tone={off.length === g.items.length && g.items.length ? "soft" : "sage"}
                label={g.label}
              >
                <Icon name={g.icon} size={18} />
              </StitchedTile>
              <h2>{g.label}</h2>
              <small>
                {g.items.length} check{g.items.length === 1 ? "" : "s"}
                {off.length ? ` · ${off.length} off` : ""}
              </small>
            </header>
            {g.id === "containers" && <ContainersSwitch name={name} />}
            {g.items.length > 0 && (
              <ul className={styles.checks}>
                {g.items.map((check) => (
                  <CheckRow
                    key={check.key}
                    info={checkInfo(check.key)}
                    check={check}
                    reading={readingFor(check.key, facts, parsed)}
                    open={editing === check.key}
                    drawn={lastEditing === check.key}
                    mounts={mounts}
                    services={services}
                    pending={saveChecks.isPending}
                    onToggle={() => setEditing(editing === check.key ? null : check.key)}
                    onSave={(s) => save(check.key, s)}
                  />
                ))}
              </ul>
            )}
          </Panel>
        );
      })}
    </div>
  );
}
