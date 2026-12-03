/**
 * One section of a group: its heading, a line on what it is for, its fields on a grid, and what
 * it offers besides (a connection test, the digest preview, the webhook list…). Model provider
 * fields that do not apply to the chosen provider are hidden, never cleared.
 */
import { Panel, SectionHeading } from "../../ui/kit";
import { Backups } from "./Backups";
import { ConnectionTest } from "./ConnectionTest";
import { currentAt, fieldState, useSettingsState, type SettingsState } from "./context";
import { DigestPreview } from "./DigestPreview";
import { Field } from "./Field";
import { Probes } from "./Probes";
import { providerShows, type FieldSpec, type SectionSpec } from "./spec";
import { Updates } from "./Updates";
import { Usage } from "./Usage";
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

/** The section. */
export function Section({ section }: { section: SectionSpec }) {
  const state = useSettingsState();
  const fields = sectionFields(state, section);
  const headingId = `settings-${section.id}`;
  return (
    <Panel className={styles.section} aria-labelledby={headingId}>
      <SectionHeading id={headingId}>{section.title}</SectionHeading>
      {section.intro && <p className={styles.intro}>{section.intro}</p>}
      {fields.length > 0 && (
        <div className={styles.fields}>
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
      <Extra section={section} />
    </Panel>
  );
}
