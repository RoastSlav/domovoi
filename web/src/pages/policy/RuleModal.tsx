/**
 * Writing one rule of the draft, in a modal: the fields, the conditions, a name and a note, and
 * the rule read back as the sentence it will be, live. Saving replaces the whole draft with this
 * rule in place; a change to a locked prohibition asks for the password in the same box.
 */
import { useId, useState } from "react";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Icon } from "../../ui/icons";
import { Button } from "../../ui/kit";
import { Modal } from "../../ui/Modal";
import { Result } from "../incidents/Result";
import { ConditionFields } from "./ConditionFields";
import { useSaveRules } from "./draftSave";
import type { Action } from "./names";
import type { Rule } from "./queries";
import { recordedOnly } from "./RuleLine";
import { hasTargets, RuleFields } from "./RuleFields";
import {
  newRuleId,
  ruleIdProblem,
  ruleSentence,
  sentenceText,
  touchesLock,
  type Names,
} from "./words";
import styles from "./Policy.module.css";

type Host = Schemas["HostDto"];

/** A fresh rule: ask before restarting a service anywhere. */
export function blankRule(): Rule {
  return {
    id: "",
    enabled: true,
    shadow: false,
    locked: false,
    host: { kind: "all" },
    capability: { kind: "contract", contract: "unit.restart" },
    targets: { kind: "any" },
    conditions: [],
    outcome: "require_approval",
    note: "",
  };
}

/** The modal. `editing` is the rule being changed, or null for a new one. */
export function RuleModal({
  open,
  editing,
  draft,
  names,
  hosts,
  actions,
  zone,
  onClose,
  onSaved,
}: {
  open: boolean;
  editing: Rule | null;
  draft: { revision: number; rules: Rule[] };
  names: Names;
  hosts: readonly Host[];
  actions: readonly Action[];
  zone: string;
  onClose: () => void;
  onSaved: (said: string) => void;
}) {
  // The dialog fades out after it closes, so it keeps what it was opened with (the form, the rule,
  // the title) until the next opening; each opening starts a fresh form.
  const [opening, setOpening] = useState({ count: open ? 1 : 0, open, rule: editing });
  if (open !== opening.open) {
    setOpening(
      open
        ? { count: opening.count + 1, open, rule: editing }
        : { count: opening.count, open, rule: opening.rule },
    );
  }
  const held = open ? editing : opening.rule;
  return (
    <Modal
      open={open}
      onClose={onClose}
      title={held ? "Change a rule" : "Add a rule"}
      note="Saved into the draft. Nothing changes until you publish it."
    >
      {opening.count > 0 && (
        <RuleForm
          key={opening.count}
          start={held}
          draft={draft}
          names={names}
          hosts={hosts}
          actions={actions}
          zone={zone}
          onClose={onClose}
          onSaved={onSaved}
        />
      )}
    </Modal>
  );
}

function RuleForm({
  start,
  draft,
  names,
  hosts,
  actions,
  zone,
  onClose,
  onSaved,
}: {
  start: Rule | null;
  draft: { revision: number; rules: Rule[] };
  names: Names;
  hosts: readonly Host[];
  actions: readonly Action[];
  zone: string;
  onClose: () => void;
  onSaved: (said: string) => void;
}) {
  const id = useId();
  const [rule, setRule] = useState<Rule>(start ?? blankRule());
  const [named, setNamed] = useState(Boolean(start));
  const [left, setLeft] = useState(false);
  const [password, setPassword] = useState("");
  const save = useSaveRules();

  const taken = new Set(draft.rules.map((r) => r.id).filter((x) => x !== start?.id));
  const ruleId = named ? rule.id : newRuleId(rule, names, taken);
  const shaped: Rule = {
    ...rule,
    id: ruleId,
    targets: hasTargets(rule, actions) ? rule.targets : { kind: "any" },
  };
  const next = start
    ? draft.rules.map((r) => (r.id === start.id ? shaped : r))
    : [...draft.rules, shaped];
  const locked = touchesLock(draft.rules, next);
  const problem =
    ruleIdProblem(ruleId) ?? (taken.has(ruleId) ? "Another rule has this name." : undefined);
  // A name typed by hand is judged once the field is left, never mid-word.
  const shown = problem && (left || !named) ? problem : undefined;
  const said = sentenceText(ruleSentence(shaped, names, zone));

  return (
    <form
      className={styles.modalForm}
      onSubmit={(event) => {
        event.preventDefault();
        save.mutate(
          { rules: next, base: draft.revision, password: locked ? password : undefined },
          {
            onSuccess: () => {
              onSaved(start ? `Changed ${ruleId} in the draft.` : `Added ${ruleId} to the draft.`);
              onClose();
            },
          },
        );
      }}
    >
      <RuleFields rule={rule} hosts={hosts} actions={actions} onChange={setRule} />
      <ConditionFields
        conditions={rule.conditions ?? []}
        zone={zone}
        onChange={(conditions) => setRule({ ...rule, conditions })}
      />
      <div className={styles.formRow}>
        <div className={styles.field}>
          <label htmlFor={`${id}-note`}>Note</label>
          <input
            id={`${id}-note`}
            value={rule.note ?? ""}
            maxLength={500}
            placeholder="Why this rule exists"
            onChange={(e) => setRule({ ...rule, note: e.target.value })}
          />
        </div>
        <div className={styles.field}>
          <label htmlFor={`${id}-name`}>Name</label>
          <input
            id={`${id}-name`}
            className={styles.mono}
            value={ruleId}
            aria-invalid={shown ? true : undefined}
            onBlur={() => setLeft(true)}
            aria-describedby={`${id}-name-why`}
            onChange={(e) => {
              setNamed(true);
              setRule({ ...rule, id: e.target.value });
            }}
          />
          <small id={`${id}-name-why`}>{shown ?? "How the trace and the history name it."}</small>
        </div>
      </div>

      <div className={styles.readBack} aria-live="polite">
        <span className={styles.soft}>Reads as</span>
        <p>{said}</p>
        <Collapse open={recordedOnly(shaped) && !shaped.shadow}>
          <small className={styles.soft}>
            <Icon name="info" size={13} /> Only service restarts and source blocks run on their own;
            for anything else this is recorded for comparison and Domovoi still asks you.
          </small>
        </Collapse>
      </div>

      <Collapse open={locked}>
        <div className={`${styles.field} ${styles.password}`}>
          <label htmlFor={`${id}-password`}>Your password</label>
          <input
            id={`${id}-password`}
            type="password"
            autoComplete="current-password"
            value={password}
            aria-describedby={`${id}-password-why`}
            onChange={(e) => setPassword(e.target.value)}
          />
          <small id={`${id}-password-why`}>This touches a locked prohibition.</small>
        </div>
      </Collapse>

      <Result of={save} success="Saved." />
      <div className={styles.formBar}>
        <Button variant="link" onClick={onClose}>
          Cancel
        </Button>
        <Button
          type="submit"
          variant="primary"
          disabledReason={
            save.isPending
              ? "Saving…"
              : problem
                ? problem
                : locked && !password
                  ? "Enter your password."
                  : undefined
          }
        >
          {start ? "Save rule" : "Add rule"}
        </Button>
      </div>
    </form>
  );
}
