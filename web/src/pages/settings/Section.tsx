/**
 * One section of a group: its heading, a line on what it is for, its settings as rows, and what
 * it offers besides (a connection test, the digest preview, the webhook list…). A section that
 * one switch turns on carries that switch in its heading; the rest folds away while it is off,
 * and a line says what off means or what on still needs. Model provider fields that do not apply
 * to the chosen provider are hidden, never cleared.
 */
import { Collapse } from "../../ui/Collapse";
import { Panel, SectionHeading } from "../../ui/kit";
import { Backups } from "./Backups";
import { isOn, Master } from "./Master";
import { isSecretOp } from "./model";
import { StatusLine, type Status } from "./StatusLine";
import { ConnectionTest } from "./ConnectionTest";
import { currentAt, fieldState, useSettingsState, type SettingsState } from "./context";
import { DigestPreview } from "./DigestPreview";
import { Field } from "./Field";
import { Probes } from "./Probes";
import { providerShows, type FieldSpec, type SectionSpec } from "./spec";
import { Updates } from "./Updates";
import { Usage } from "./Usage";
import { Notifiers } from "./Notifiers";
import { Webhooks } from "./Webhooks";
import styles from "./Settings.module.css";

const RETENTION_NAMES: Record<string, string> = {
  signals_days: "Signals",
  incident_timeline_days: "Incident timelines",
  conversations_days: "Conversations",
  notifications_days: "Notification state",
  triage_cache_days: "Cached triage reports",
  resolved_advisories_days: "Resolved advisories",
  retracted_facts_days: "Withdrawn facts",
  operation_journal_days: "Operation journal",
  execution_outputs_days: "Raw action output",
};

function retentionFields(state: SettingsState): FieldSpec[] {
  return state.summary.retention.entries.map((entry) => ({
    path: `retention.${entry.key}`,
    label: RETENTION_NAMES[entry.key] ?? entry.key,
    kind: "number",
    unit: "days",
    help: entry.applies_once
      ? `Not applied yet: applies once ${entry.applies_once}.`
      : `Default ${entry.default_days} days.`,
  }));
}

/** The fields this section shows now. */
export function sectionFields(state: SettingsState, section: SectionSpec): FieldSpec[] {
  if (section.extra === "retention") return retentionFields(state);
  return section.fields.filter((f) => {
    const slot = f.path.match(/^(llm\.(primary|secondary))\./)?.[1];
    if (!slot) return true;
    const kind = currentAt(state, `${slot}.kind`);
    if (typeof kind !== "string") return f.path === `${slot}.kind`;
    return providerShows(kind, f.path);
  });
}

function Extra({ section }: { section: SectionSpec }) {
  switch (section.extra) {
    case "test-discord":
      return <ConnectionTest kind="discord" prefix="discord" label="Send a test message" />;
    case "test-discord-webhook":
      return (
        <ConnectionTest
          kind="discord-webhook"
          prefix="discord.webhook_url"
          label="Send a test message"
        />
      );
    case "test-telegram":
      return <ConnectionTest kind="telegram" prefix="telegram" label="Send a test message" />;
    case "test-heartbeat":
      return <ConnectionTest kind="heartbeat" prefix="heartbeat" label="Ping it now" />;
    case "test-llm-primary":
      return (
        <ConnectionTest kind="llm" slot="primary" prefix="llm.primary" label="Ask the model" />
      );
    case "test-llm-secondary":
      return (
        <ConnectionTest kind="llm" slot="secondary" prefix="llm.secondary" label="Ask the model" />
      );
    case "digest":
      return <DigestPreview />;
    case "webhooks":
      return <Webhooks />;
    case "notifiers":
      return <Notifiers />;
    case "probes":
      return <Probes />;
    case "usage":
      return <Usage />;
    case "backups":
      return <Backups />;
    case "updates":
      return <Updates />;
    default:
      return null;
  }
}

/** Whether a field has no value now: nothing saved, or a change that clears it. */
function missing(state: SettingsState, spec: FieldSpec): boolean {
  const { saved, draft } = fieldState(state, spec);
  if (draft === null || (draft !== undefined && isSecretOp(draft) && "clear" in draft)) return true;
  if (draft !== undefined) return draft === "" || (Array.isArray(draft) && draft.length === 0);
  return saved === undefined || saved === null || saved === "";
}

/** The line under a switched section's heading: what off means, or what on still needs. */
function statusLine(state: SettingsState, section: SectionSpec, on: boolean): Status | null {
  if (!on) return section.offNote ? { tone: "off", text: section.offNote } : null;
  const lacking = (section.needs ?? [])
    .map((path) => section.fields.find((f) => f.path === path))
    .filter((f): f is FieldSpec => f !== undefined && missing(state, f))
    .map((f) => f.label);
  if (lacking.length === 0) return null;
  const list =
    lacking.length === 1 ? lacking[0] : `${lacking.slice(0, -1).join(", ")} and ${lacking.at(-1)}`;
  return { tone: "needs", text: `Set ${list} before it can run.` };
}

/** The section. */
export function Section({ section }: { section: SectionSpec }) {
  const state = useSettingsState();
  const toggle = section.fields.find((f) => f.path === section.toggle);
  const fields = sectionFields(state, section).filter((f) => f !== toggle);
  const headingId = `settings-${section.id}`;
  const master = toggle ? fieldState(state, toggle) : null;
  const on = master ? isOn(master) : true;
  // A problem in a folded field keeps the section open, so it can be seen and fixed.
  const open =
    on || section.keepLimitsVisible === true || fields.some((f) => state.problems[f.path]);
  const status = statusLine(state, section, on);
  const body = (
    <>
      {fields.length > 0 && (
        <div className={styles.fields} data-idle={!on || undefined}>
          {fields.map((spec) => (
            <Field
              key={spec.path}
              state={fieldState(state, spec)}
              onChange={(next) => state.set(spec.path, next)}
              onUndo={() => state.undo(spec.path)}
            />
          ))}
        </div>
      )}
      {!section.extraWhenOff && <Extra section={section} />}
    </>
  );
  return (
    <Panel className={styles.section} aria-labelledby={headingId} data-off={!open || undefined}>
      <div className={styles.sectionHead}>
        <div className={styles.sectionTitle}>
          <SectionHeading id={headingId}>{section.title}</SectionHeading>
          {section.intro && <p className={styles.intro}>{section.intro}</p>}
          {toggle && <StatusLine status={status} />}
        </div>
        {toggle && master && (
          <Master
            state={master}
            onChange={(next) => state.set(toggle.path, next)}
            onUndo={() => state.undo(toggle.path)}
          />
        )}
      </div>
      {toggle ? (
        <Collapse open={open}>
          <div className={styles.sectionBody}>{body}</div>
        </Collapse>
      ) : (
        <div className={styles.sectionBody}>{body}</div>
      )}
      {section.extraWhenOff && (
        <div className={styles.sectionBody}>
          <Extra section={section} />
        </div>
      )}
    </Panel>
  );
}
