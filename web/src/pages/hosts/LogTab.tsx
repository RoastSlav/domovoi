/** The agent's own log, read from the host when asked: oldest first, redacted by the hub. */
import { useState } from "react";
import { Select } from "../../ui/fields";
import { Button, Panel } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { absolute } from "../incidents/Time";
import { useAgentLog } from "./queries";
import { levelTone } from "./tone";
import styles from "./HostPage.module.css";

const LEVELS = ["error", "warn", "info", "debug"] as const;
const SIZES = ["200", "500", "2000"] as const;

/** The Agent log tab. */
export function LogTab({ name, connected }: { name: string; connected: boolean }) {
  const [level, setLevel] = useState<(typeof LEVELS)[number]>("info");
  const [lines, setLines] = useState<(typeof SIZES)[number]>("200");
  const log = useAgentLog(name, level, Number(lines));
  return (
    <div className={styles.tabBody}>
      <div className={styles.logBar} role="group" aria-label="What to read">
        <Select
          label="Level"
          value={level}
          onChange={setLevel}
          options={LEVELS.map((l) => ({
            value: l,
            label:
              l === "warn"
                ? "Warnings and worse"
                : l === "error"
                  ? "Errors only"
                  : l === "info"
                    ? "Info and worse"
                    : "Everything",
          }))}
        />
        <Select
          label="Lines"
          value={lines}
          onChange={setLines}
          options={SIZES.map((s) => ({ value: s, label: `Last ${s}` }))}
        />
        <Button
          icon="verified"
          onClick={() => void log.refetch()}
          disabledReason={log.isFetching ? "Reading…" : undefined}
        >
          Read again
        </Button>
      </div>
      <Panel className={styles.card}>
        {!connected ? (
          <EmptyState>The agent is not connected, so its log cannot be read now.</EmptyState>
        ) : log.isPending ? (
          <Loading label="Reading the log from the host" />
        ) : log.isError ? (
          <LoadError error={log.error} onRetry={() => void log.refetch()} />
        ) : log.data.length === 0 ? (
          <EmptyState>Nothing at this level.</EmptyState>
        ) : (
          <ol className={styles.log} aria-label="Agent log, oldest first">
            {log.data.map((line, i) => (
              <li key={`${line.at}-${i}`}>
                <time dateTime={line.at}>{absolute(line.at)}</time>
                <span className={styles[`lv_${levelTone(line.level)}`]}>{line.level}</span>
                <span className={styles.soft}>{line.target}</span>
                <span>{line.message}</span>
              </li>
            ))}
          </ol>
        )}
      </Panel>
    </div>
  );
}
