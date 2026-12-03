/**
 * Whether backups work, read from the audit log (the hub has no backup API): the newest entries,
 * a failure in red. Restoring is a command-line step with the hub stopped.
 */
import { CopyButton } from "../../ui/CopyButton";
import { StatusText } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { relative } from "../incidents/Time";
import { useBackups } from "./queries";
import styles from "./Settings.module.css";

type Detail = {
  file?: string;
  name?: string;
  size?: number;
  bytes?: number;
  error?: string;
  why?: string;
};

function parse(text: string): Detail {
  try {
    return JSON.parse(text) as Detail;
  } catch {
    return {};
  }
}

const size = (bytes?: number) =>
  bytes === undefined
    ? ""
    : bytes > 1e6
      ? ` · ${(bytes / 1e6).toFixed(1)} MB`
      : ` · ${Math.round(bytes / 1e3)} kB`;

/** The newest backup entries and how to restore. */
export function Backups() {
  const log = useBackups();
  if (log.isError) return <LoadError error={log.error} onRetry={() => void log.refetch()} />;
  if (!log.data) return <Loading label="Reading the backup record" delay={300} />;
  const rows = log.data.items;
  return (
    <div className={styles.extraBlock}>
      {rows.length === 0 ? (
        <EmptyState>
          No backup has been recorded yet. The first one runs tonight at 04:00.
        </EmptyState>
      ) : (
        <ul className={styles.plainList}>
          {rows.map((row) => {
            const d = parse(row.detail);
            const failed = row.kind.endsWith("failed");
            const what = failed
              ? (d.error ?? d.why ?? "")
              : `${d.file ?? d.name ?? ""}${size(d.size ?? d.bytes)}`;
            return (
              <li key={row.seq}>
                <StatusText tone={failed ? "red" : "sage"} icon={failed ? "alert" : "archive"}>
                  {failed ? "Failed" : row.kind.endsWith("restored") ? "Restored" : "Backed up"}
                </StatusText>
                <span className={styles.soft}>
                  {relative(row.at)}
                  {what ? ` · ${what}` : ""}
                </span>
              </li>
            );
          })}
        </ul>
      )}
      <p className={styles.soft}>
        To restore, stop the hub and run <code>domovoi restore &lt;file&gt;</code>. Saved secrets
        need this hub's own <code>secret.key</code>, which backups do not hold.
      </p>
      <CopyButton text="domovoi restore <file>" label="Copy the command" variant="link" />
    </div>
  );
}
