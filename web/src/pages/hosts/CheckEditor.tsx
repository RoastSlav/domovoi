/**
 * Editing one check on one host: on or off, how often, and its levels, each field with its unit
 * and the agent's own value. Levels with a warning and a critical are drawn on a scale that moves
 * as they are typed, with the latest reading on it. Bad values are refused before saving; the
 * agent checks again when the change arrives.
 */
import { useState, type FormEvent } from "react";
import type { Schemas } from "../../api/client";
import { Segmented } from "../../ui/fields";
import { Button } from "../../ui/kit";
import { duration } from "../operations/OperationHeader";
import type { CheckInfo } from "./checkCatalog";
import { agentValues, problems, type Values } from "./checkSettings";
import { LevelScale } from "./LevelScale";
import { ListField, MountsField, NumberField, type MountRow } from "./SettingFields";
import styles from "./Checks.module.css";

type Check = Schemas["HostCheckDto"];
type Settings = Schemas["CheckSettingsDto"];

const PRESETS = [10, 30, 60, 300, 900, 3600, 21600];

function parse(text: string): number | undefined | typeof NaN {
  const t = text.trim().replace(",", ".");
  return t === "" ? undefined : Number(t);
}

function mountRows(values: Values): MountRow[] {
  const mounts = (values.mounts ?? {}) as Record<string, Values>;
  return Object.entries(mounts).map(([mount, v]) => ({
    mount,
    warning: v.warning_free_pct === undefined ? "" : String(v.warning_free_pct),
    critical: v.critical_free_pct === undefined ? "" : String(v.critical_free_pct),
  }));
}

/** The editor for one check. */
export function CheckEditor({
  info,
  check,
  reading,
  mounts,
  services,
  pending,
  onSave,
  onCancel,
}: {
  info: CheckInfo;
  check: Check | undefined;
  reading: number | null;
  mounts: readonly string[];
  services: readonly string[];
  pending: boolean;
  onSave: (settings: Settings | null) => void;
  onCancel: () => void;
}) {
  const agent = agentValues(info, check);
  const over = (check?.overrides?.thresholds ?? {}) as Values;
  const agentEvery = check?.reported?.interval_seconds ?? null;
  const [enabled, setEnabled] = useState(
    (check?.overrides?.enabled ?? check?.reported?.enabled ?? true) ? "on" : "off",
  );
  const [every, setEvery] = useState(String(check?.overrides?.interval_seconds ?? "agent"));
  const [texts, setTexts] = useState<Record<string, string>>(() =>
    Object.fromEntries(
      Object.entries(over)
        .filter(([, v]) => typeof v === "number")
        .map(([k, v]) => [k, String(v)]),
    ),
  );
  const [lists, setLists] = useState<Record<string, string[]>>(() =>
    Object.fromEntries(
      info.settings
        .filter((s) => s.kind === "list")
        .map((s) => [s.key, ((over[s.key] ?? agent[s.key] ?? []) as string[]).slice()]),
    ),
  );
  const [rows, setRows] = useState(() => mountRows(over));

  const typed = Object.fromEntries(Object.entries(texts).map(([k, t]) => [k, parse(t)]));
  const values: Values = { ...agent, ...lists };
  for (const [k, v] of Object.entries(typed)) if (v !== undefined) values[k] = v;
  const found = problems(info, values);
  const rowProblem = rows.find(
    (r) => !r.mount.trim() || [r.warning, r.critical].some((t) => Number.isNaN(parse(t))),
  );
  const firstProblem = Object.entries(found)[0];
  const blocked = firstProblem
    ? `${info.settings.find((s) => s.key === firstProblem[0])?.label ?? firstProblem[0]}: ${firstProblem[1]}`
    : rowProblem
      ? "Each disk needs a mount point and numbers."
      : undefined;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (blocked) return;
    const thresholds: Values = {};
    for (const [k, v] of Object.entries(typed)) if (v !== undefined) thresholds[k] = v;
    for (const [k, items] of Object.entries(lists)) {
      if (JSON.stringify(items) !== JSON.stringify(agent[k] ?? [])) thresholds[k] = items;
    }
    if (rows.length) {
      thresholds.mounts = Object.fromEntries(
        rows.map((r) => {
          const own: Values = {};
          const w = parse(r.warning);
          const c = parse(r.critical);
          if (w !== undefined) own.warning_free_pct = w;
          if (c !== undefined) own.critical_free_pct = c;
          return [r.mount.trim(), own];
        }),
      );
    }
    onSave({
      enabled: enabled === "on",
      interval_seconds: every === "agent" ? null : Number(every),
      // The API types thresholds as an empty object; each check defines its own keys.
      thresholds: thresholds as Settings["thresholds"],
    });
  };

  const presets = PRESETS.filter((s) => s >= info.minInterval);
  if (every !== "agent" && !presets.includes(Number(every))) presets.push(Number(every));
  return (
    <form className={styles.editor} onSubmit={submit} aria-label={`Edit ${info.title}`}>
      <div className={styles.editorTop}>
        <Segmented
          label="Run this check"
          value={enabled}
          onChange={setEnabled}
          options={[
            { value: "on", label: "On" },
            { value: "off", label: "Off" },
          ]}
        />
        <Segmented
          label="How often"
          value={every}
          onChange={setEvery}
          options={[
            { value: "agent", label: agentEvery ? `Agent's (${duration(agentEvery)})` : "Agent's" },
            ...presets.sort((a, b) => a - b).map((s) => ({ value: String(s), label: duration(s) })),
          ]}
        />
      </div>
      {info.scale && <LevelScale info={info} values={values} reading={reading} />}
      {info.settings.length > 0 && (
        <div className={styles.fields}>
          {info.settings.map((s) =>
            s.kind === "number" ? (
              <NumberField
                key={s.key}
                setting={s}
                text={texts[s.key] ?? ""}
                agent={typeof agent[s.key] === "number" ? (agent[s.key] as number) : null}
                problem={found[s.key]}
                onText={(t) => setTexts({ ...texts, [s.key]: t })}
              />
            ) : s.kind === "list" ? (
              <ListField
                key={s.key}
                setting={s}
                items={lists[s.key] ?? []}
                suggestions={
                  s.suggest === "mounts" ? mounts : s.suggest === "services" ? services : []
                }
                onChange={(items) => setLists({ ...lists, [s.key]: items })}
              />
            ) : (
              <MountsField key={s.key} rows={rows} mounts={mounts} onChange={setRows} />
            ),
          )}
        </div>
      )}
      <div className={styles.formActions}>
        <Button type="submit" variant="primary" disabledReason={pending ? "Saving…" : blocked}>
          Save for this host
        </Button>
        {check?.overrides && (
          <Button onClick={() => onSave(null)} disabledReason={pending ? "Saving…" : undefined}>
            Use the agent's settings
          </Button>
        )}
        <Button variant="link" onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
