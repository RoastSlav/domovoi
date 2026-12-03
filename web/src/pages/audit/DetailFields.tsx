/**
 * An entry's detail in words: each field with a plain name, host ids as host names, lists cut to
 * six with the rest counted, nested values as compact mono JSON. A detail that is not an object
 * (cut short mid-way, or a bare value) is shown as it was recorded.
 */
import type { HostNames } from "./AuditRow";
import type { Detail } from "./words";
import styles from "./Audit.module.css";

const NAMES: Record<string, string> = {
  plan_hash: "Plan",
  approval_channel: "Approved through",
  typed_confirmation: "Name typed",
  size_bytes: "Size",
  ip: "From address",
  undone_revision: "Undid revision",
  first_broken_seq: "First broken entry",
};

/** "plan_hash" → "Plan hash", with a few names said better. */
export function fieldName(key: string): string {
  if (NAMES[key]) return NAMES[key];
  const words = key.replace(/[_.]/g, " ");
  return words.charAt(0).toUpperCase() + words.slice(1);
}

const ID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

function Value({ value, hosts }: { value: unknown; hosts: HostNames }) {
  if (value === null || value === undefined) return <span className={styles.soft}>none</span>;
  if (typeof value === "boolean") return <>{value ? "Yes" : "No"}</>;
  if (typeof value === "number")
    return <span className={styles.num}>{value.toLocaleString("en-GB")}</span>;
  if (typeof value === "string") {
    const hostId = value.startsWith("host:") ? value.slice(5) : value;
    const host = hosts.get(hostId);
    if (host) return <>{host.name}</>;
    if (ID.test(value) || /^[0-9a-f]{16,}$/i.test(value))
      return <span className={styles.mono}>{value}</span>;
    return <>{value}</>;
  }
  if (Array.isArray(value)) {
    if (value.length === 0) return <span className={styles.soft}>none</span>;
    const shown = value.slice(0, 6);
    const simple = shown.every((v) => typeof v !== "object" || v === null);
    if (simple) {
      const rest = value.length - shown.length;
      return (
        <span className={styles.mono}>
          {shown.map(String).join(", ")}
          {rest > 0 && <span className={styles.soft}> +{rest} more</span>}
        </span>
      );
    }
  }
  return <code className={styles.json}>{JSON.stringify(value)}</code>;
}

/** The fields. `raw` is the detail text as recorded, for a detail that is not an object. */
export function DetailFields({
  detail,
  raw,
  hosts,
}: {
  detail: Detail;
  raw: string;
  hosts: HostNames;
}) {
  const entries = Object.entries(detail);
  if (entries.length === 0) {
    return raw && raw !== "{}" ? (
      <code className={styles.json}>{raw}</code>
    ) : (
      <p className={styles.soft}>Nothing more was recorded.</p>
    );
  }
  return (
    <dl className={styles.fields}>
      {entries.map(([key, value]) => (
        <div key={key}>
          <dt>{fieldName(key)}</dt>
          <dd>
            <Value value={value} hosts={hosts} />
          </dd>
        </div>
      ))}
    </dl>
  );
}
