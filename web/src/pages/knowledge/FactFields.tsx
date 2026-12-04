/**
 * The fields of the "state a fact" form: what the fact is about (a host, a container or service
 * on it, or a named thing), and its value, drawn for its predicate. Values are built into the
 * shape the hub expects; the hub validates them and its words come back next to the form.
 */
import { useId } from "react";
import type { Schemas } from "../../api/client";
import { Select, type Option } from "../../ui/fields";
import { browserZone, localInputToUtcIso } from "../../ui/localTimes";
import styles from "./Knowledge.module.css";
import { hostOption } from "../hosts/options";

/** A choice in the "about" select: a full subject, or a container or service still to name. */
export type About = string;

/** The "about" options: each host, a container or service on it, then each named thing. */
export function aboutOptions(
  hosts: Schemas["HostDto"][],
  entities: Schemas["EntityDto"][],
): Option<About>[] {
  return [
    ...hosts.flatMap((h) => [
      hostOption(h, `host:${h.id}`),
      {
        value: `container@${h.id}`,
        label: `A container on ${h.name}`,
        icon: "hostContainer" as const,
      },
      { value: `unit@${h.id}`, label: `A service on ${h.name}`, icon: "settings" as const },
    ]),
    ...entities.map((e) => ({
      value: `entity:${e.id}`,
      label: `${e.name} (${e.kind})`,
      icon: "knowledge" as const,
    })),
  ];
}

/** The subject kind an "about" choice stands for. */
export function aboutKind(about: About): "host" | "container" | "unit" | "entity" {
  if (about.startsWith("container@")) return "container";
  if (about.startsWith("unit@")) return "unit";
  if (about.startsWith("entity:")) return "entity";
  return "host";
}

/** The subject reference for an "about" choice and a container or service name. */
export function subjectOf(about: About, name: string): string {
  const kind = aboutKind(about);
  if (kind === "container" || kind === "unit")
    return `${kind}:${about.split("@")[1]}/${name.trim()}`;
  return about;
}

/** What the value fields hold, as typed. */
export type ValueInput = { text: string; starts: string; ends: string; note: string };

export const EMPTY_VALUE: ValueInput = { text: "", starts: "", ends: "", note: "" };

/** The value the hub expects for a predicate, from what was typed. */
export function valueOf(predicate: string, v: ValueInput): unknown {
  switch (predicate) {
    case "never_restart":
      return true;
    case "criticality":
      return v.text || "warning";
    case "trusted_cidr":
    case "management_path":
      return { cidr: v.text.trim() };
    case "maintenance_window":
      return {
        starts_at: v.starts ? localInputToUtcIso(v.starts) : "",
        ends_at: v.ends ? localInputToUtcIso(v.ends) : "",
        ...(v.note.trim() ? { note: v.note.trim() } : {}),
      };
    default:
      return v.text.trim();
  }
}

/** Why the value cannot be sent yet, or nothing. */
export function valueMissing(predicate: string, v: ValueInput): string | undefined {
  if (predicate === "never_restart" || predicate === "criticality") return undefined;
  if (predicate === "maintenance_window") {
    return v.starts && v.ends ? undefined : "Choose when the window starts and ends.";
  }
  return v.text.trim() ? undefined : "Write the information first.";
}

function Text({
  label,
  value,
  onChange,
  hint,
  placeholder,
  type = "text",
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  hint?: string;
  placeholder?: string;
  type?: string;
}) {
  const id = useId();
  return (
    <div className={styles.field}>
      <label htmlFor={id}>{label}</label>
      <input
        id={id}
        type={type}
        value={value}
        placeholder={placeholder}
        aria-describedby={hint ? `${id}-hint` : undefined}
        onChange={(e) => onChange(e.target.value)}
      />
      {hint && <small id={`${id}-hint`}>{hint}</small>}
    </div>
  );
}

/** The free text of a fact, with room to write it and a count where there is a limit. */
function Information({
  value,
  onChange,
  limit,
}: {
  value: string;
  onChange: (v: string) => void;
  limit?: number;
}) {
  const id = useId();
  return (
    <div className={`${styles.field} ${styles.wide}`}>
      <label htmlFor={id}>Information</label>
      <textarea
        id={id}
        className={styles.information}
        rows={4}
        value={value}
        maxLength={limit}
        aria-describedby={limit ? `${id}-count` : undefined}
        onChange={(e) => onChange(e.target.value)}
      />
      {limit && (
        <small id={`${id}-count`}>
          {value.length} of {limit} characters
        </small>
      )}
    </div>
  );
}

/** The value field (or fields) for a predicate. */
export function ValueFields({
  predicate,
  value,
  onChange,
  subjects,
}: {
  predicate: string;
  value: ValueInput;
  onChange: (next: ValueInput) => void;
  /** What a "needs" fact may point at. */
  subjects: Option<string>[];
}) {
  const set = (patch: Partial<ValueInput>) => onChange({ ...value, ...patch });
  switch (predicate) {
    case "never_restart":
      return <p className={styles.soft}>Nothing more to say: Domovoi will leave it running.</p>;
    case "criticality":
      return (
        <Select
          label="Importance"
          layout="form"
          value={value.text || "warning"}
          onChange={(text) => set({ text })}
          options={[
            { value: "warning", label: "Warning" },
            { value: "critical", label: "Critical" },
          ]}
        />
      );
    case "depends_on":
      return (
        <Select
          label="Needs"
          layout="form"
          value={value.text}
          onChange={(text) => set({ text })}
          options={[{ value: "", label: "Choose…" }, ...subjects]}
        />
      );
    case "trusted_cidr":
    case "management_path":
      return (
        <Text
          label="Network"
          value={value.text}
          onChange={(text) => set({ text })}
          placeholder="192.168.1.0/24"
          hint="An address range in CIDR form."
        />
      );
    case "maintenance_window":
      return (
        <>
          <Text
            label="Starts"
            hint={`Your time (${browserZone()}).`}
            type="datetime-local"
            value={value.starts}
            onChange={(starts) => set({ starts })}
          />
          <Text
            label="Ends"
            type="datetime-local"
            value={value.ends}
            onChange={(ends) => set({ ends })}
          />
          <Text label="Why (optional)" value={value.note} onChange={(note) => set({ note })} />
        </>
      );
    default:
      return (
        <Information
          value={value.text}
          onChange={(text) => set({ text })}
          limit={predicate === "owner_note" ? 1000 : undefined}
        />
      );
  }
}
