/**
 * The version this hub runs and whether a newer one exists, with its notes and the commands to
 * upgrade. The UI never upgrades anything itself; the commands are there to copy.
 */
import { CopyButton } from "../../ui/CopyButton";
import { Button, StatusText, Tag } from "../../ui/kit";
import { Markdown } from "../../ui/Markdown";
import { describeError, LoadError, Loading } from "../../ui/states";
import { relative } from "../incidents/Time";
import { useCheckUpdate, useUpdate } from "./queries";
import styles from "./Settings.module.css";

/** The version block. */
export function Updates() {
  const update = useUpdate();
  const check = useCheckUpdate();
  if (update.isError)
    return <LoadError error={update.error} onRetry={() => void update.refetch()} />;
  if (!update.data) return <Loading label="Reading the version" delay={300} />;
  const u = update.data;
  const commands: Array<[string, string]> = [];
  const hub = u.upgrade_command ?? u.hub_command;
  if (hub) commands.push(["Upgrade this hub", hub]);
  if (u.agent_command) commands.push(["Upgrade an agent", u.agent_command]);
  if (u.docker_command) commands.push(["Docker", u.docker_command]);
  return (
    <div className={styles.extraBlock}>
      <div className={styles.versionLine}>
        <span className={styles.version}>Domovoi {u.current}</span>
        {u.newer ? (
          <Tag tone="blue" icon="arrowDown">
            {u.latest} is out
          </Tag>
        ) : u.latest ? (
          <Tag tone="sage" icon="ok">
            Up to date
          </Tag>
        ) : null}
        <span className={styles.soft}>
          {u.checked_at ? `Checked ${relative(u.checked_at)}` : "Not checked yet"}
        </span>
        <Button
          variant="link"
          icon="refresh"
          onClick={() => check.mutate()}
          disabledReason={check.isPending ? "Checking…" : undefined}
        >
          Check now
        </Button>
        {check.isError && (
          <span className={styles.shake}>
            <StatusText tone="red" icon="alert">
              {describeError(check.error)}
            </StatusText>
          </span>
        )}
      </div>
      {u.newer && u.notes && (
        <div className={styles.preview}>
          <Markdown text={u.notes} document />
        </div>
      )}
      {u.newer && commands.length > 0 && (
        <ul className={styles.commands}>
          {commands.map(([label, text]) => (
            <li key={label}>
              <span className={styles.label}>{label}</span>
              <code>{text}</code>
              <CopyButton text={text} variant="link" />
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
