/**
 * What a rule says, as fields: where it applies, what it covers (one action, a kind of action, a
 * level of risk or everything), which things, what Domovoi does, and the switches (locked, trial,
 * on). Actions come from what the hosts report, so the owner picks names, not ids.
 */
import { useId, useState } from "react";
import type { Schemas } from "../../api/client";
import { Checkbox, Segmented, Select } from "../../ui/fields";
import { everyHost, hostOption } from "../hosts/options";
import type { Action } from "./names";
import type { Rule } from "./queries";
import { categoryWord, EFFECTS, effectWord } from "./words";
import styles from "./Policy.module.css";

type Host = Schemas["HostDto"];
type Covers = Rule["capability"]["kind"];

const PLACEHOLDER: Record<string, string> = {
  unit: "nginx.service, caddy.service",
  container: "jellyfin, immich",
  networksource: "203.0.113.7",
};

/** Whether the rule's action is pointed at named things (services, containers, addresses). */
export function hasTargets(rule: Rule, actions: readonly Action[]): boolean {
  if (rule.capability.kind !== "contract") return true;
  const contract = rule.capability.contract;
  return (actions.find((a) => a.contract === contract)?.targetKind ?? "host") !== "host";
}

/** The fields. `onChange` gets the whole rule after each edit. */
export function RuleFields({
  rule,
  hosts,
  actions,
  onChange,
}: {
  rule: Rule;
  hosts: readonly Host[];
  actions: readonly Action[];
  onChange: (next: Rule) => void;
}) {
  const id = useId();
  const hostId = rule.host.kind === "host" ? rule.host.host_id : "";
  const here = hostId ? actions.filter((a) => a.hosts.includes(hostId)) : actions;
  const categories = [...new Set(actions.map((a) => a.category))].sort();
  const cap = rule.capability;
  const action = cap.kind === "contract" ? actions.find((a) => a.contract === cap.contract) : null;

  const setCovers = (kind: Covers) => {
    if (kind === "any") onChange({ ...rule, capability: { kind } });
    if (kind === "effect") onChange({ ...rule, capability: { kind, effect: "mutate" } });
    if (kind === "category")
      onChange({ ...rule, capability: { kind, category: categories[0] ?? "unit.lifecycle" } });
    if (kind === "contract")
      onChange({ ...rule, capability: { kind, contract: here[0]?.contract ?? "unit.restart" } });
  };
  // What was typed stays as typed; the rule gets clean names, however they were separated.
  const [typed, setTyped] = useState(
    rule.targets.kind === "exact" ? rule.targets.names.join(", ") : "",
  );

  return (
    <div className={styles.form}>
      <div className={styles.formRow}>
        <Select
          label="Where"
          layout="form"
          value={hostId}
          onChange={(v) =>
            onChange({ ...rule, host: v ? { kind: "host", host_id: v } : { kind: "all" } })
          }
          options={[everyHost("", "All hosts"), ...hosts.map((h) => hostOption(h, h.id))]}
        />
        <Select<Covers>
          label="Covers"
          layout="form"
          value={cap.kind}
          onChange={setCovers}
          options={[
            { value: "contract", label: "One action" },
            { value: "category", label: "A kind of action" },
            { value: "effect", label: "Everything at a level of risk" },
            { value: "any", label: "Every action" },
          ]}
        />
        {cap.kind === "contract" && (
          <Select
            label="Action"
            layout="form"
            value={cap.contract}
            onChange={(contract) =>
              onChange({ ...rule, capability: { kind: "contract", contract } })
            }
            options={[
              ...(action || !cap.contract ? [] : [{ value: cap.contract, label: cap.contract }]),
              ...here.map((a) => ({ value: a.contract, label: a.title })),
            ]}
          />
        )}
        {cap.kind === "category" && (
          <Select
            label="Kind"
            layout="form"
            value={cap.category}
            onChange={(category) =>
              onChange({ ...rule, capability: { kind: "category", category } })
            }
            options={categories.map((c) => ({ value: c, label: categoryWord(c) }))}
          />
        )}
        {cap.kind === "effect" && (
          <Select
            label="Risk"
            layout="form"
            value={cap.effect}
            onChange={(effect) => onChange({ ...rule, capability: { kind: "effect", effect } })}
            options={EFFECTS.map((e) => ({ value: e, label: effectWord(e) }))}
          />
        )}
      </div>

      {hasTargets(rule, actions) && (
        <div className={styles.field}>
          <label htmlFor={`${id}-targets`}>Only these</label>
          <input
            id={`${id}-targets`}
            className={styles.mono}
            value={typed}
            placeholder={PLACEHOLDER[action?.targetKind ?? "unit"] ?? "names"}
            aria-describedby={`${id}-targets-why`}
            onChange={(e) => {
              setTyped(e.target.value);
              const kept = e.target.value.split(/[\s,;]+/).filter(Boolean);
              onChange({
                ...rule,
                targets: kept.length ? { kind: "exact", names: kept } : { kind: "any" },
              });
            }}
          />
          <small id={`${id}-targets-why`}>
            Separate names with commas or spaces; leave empty for any.
          </small>
        </div>
      )}

      <div className={styles.field}>
        <span className={styles.fieldName} aria-hidden="true">
          Then Domovoi
        </span>
        <Segmented
          label="Then Domovoi"
          hideLabel
          value={rule.outcome}
          onChange={(outcome) =>
            onChange({ ...rule, outcome, locked: outcome === "deny" ? rule.locked : false })
          }
          options={[
            { value: "allow", label: "Does it on its own" },
            { value: "require_approval", label: "Asks you first" },
            { value: "deny", label: "Never does it" },
          ]}
        />
      </div>
      <div className={styles.checks}>
        {rule.outcome === "deny" && (
          <Checkbox
            checked={rule.locked}
            onChange={(locked) => onChange({ ...rule, locked })}
            description="Beats every other rule and every limit. Changing it later needs your password."
          >
            Lock it
          </Checkbox>
        )}
        <Checkbox
          checked={rule.shadow}
          onChange={(shadow) => onChange({ ...rule, shadow })}
          description="Recorded next to the real decision, never enforced: try a rule before trusting it."
        >
          Trial only
        </Checkbox>
        <Checkbox
          checked={rule.enabled}
          onChange={(enabled) => onChange({ ...rule, enabled })}
          description="A rule switched off is kept but ignored."
        >
          Switched on
        </Checkbox>
      </div>
    </div>
  );
}
