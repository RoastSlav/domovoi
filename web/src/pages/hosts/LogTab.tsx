/**
 * The agent's own log, read from the host: oldest first, redacted by the hub. Pick how severe and
 * how many lines the host sends; follow it live; filter by words or module here; open a line for
 * every field; save what is shown to a file.
 */
import { useState } from "react";
import { SearchField, Segmented, Select } from "../../ui/fields";
import { Button, Panel } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { clockOf, levelCounts, matches, modulesOf, shortTarget, asText } from "./logs";
import { LogList } from "./LogList";
import { useAgentLog } from "./queries";
import styles from "./Log.module.css";

const LEVELS = [
  { value: "error", label: "Errors only" },
  { value: "warn", label: "Warnings and worse" },
  { value: "info", label: "Info and worse" },
  { value: "debug", label: "Debug and worse" },
  { value: "trace", label: "Everything" },
] as const;
const SIZES = ["200", "500", "1000", "2000"] as const;

type Level = (typeof LEVELS)[number]["value"];

/** Saves `text` as a file the browser downloads. */
function download(name: string, text: string) {
  const url = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  URL.revokeObjectURL(url);
}

/** The Agent log tab. */
export function LogTab({ name, connected }: { name: string; connected: boolean }) {
  const [level, setLevel] = useState<Level>("info");
  const [size, setSize] = useState<(typeof SIZES)[number]>("500");
  const [follow, setFollow] = useState(false);
  const [query, setQuery] = useState("");
  const [module, setModule] = useState("all");
  const [wrap, setWrap] = useState(true);
  const log = useAgentLog(name, level, Number(size), follow && connected);

  const all = log.data ?? [];
  const shown = all.filter((l) => (module === "all" || l.target === module) && matches(l, query));
  const counts = levelCounts(all);
  const modules = modulesOf(all);
  const first = all[0];
  const lastLine = all.at(-1);

  return (
    <div className={styles.page}>
      <Panel className={styles.toolbar}>
        {/* Every control has its label above it and they share one baseline. */}
        <div className={styles.toolRow} role="group" aria-label="What the host sends">
          <Select
            label="Show"
            layout="stacked"
            value={level}
            onChange={setLevel}
            options={LEVELS}
          />
          <Select
            label="Lines"
            layout="stacked"
            value={size}
            onChange={setSize}
            options={SIZES.map((s) => ({ value: s, label: `Last ${s}` }))}
          />
          <Segmented
            label="Updates"
            value={follow && connected ? "live" : "once"}
            onChange={(v) => setFollow(v === "live")}
            options={[
              { value: "once", label: "When asked" },
              { value: "live", label: "Follow live" },
            ]}
          />
          <div className={styles.toolEnd}>
            <Button
              icon="refresh"
              onClick={() => void log.refetch()}
              disabledReason={
                !connected ? "The agent is not connected." : log.isFetching ? "Reading…" : undefined
              }
            >
              Read again
            </Button>
            <Button
              icon="download"
              onClick={() => download(`${name}-agent.log`, asText(shown))}
              disabledReason={shown.length ? undefined : "Nothing to save."}
            >
              Save
            </Button>
          </div>
        </div>
        <div className={styles.toolRow} role="group" aria-label="What to show">
          <div className={styles.filter}>
            <span className={styles.fieldLabel} aria-hidden="true">
              Filter
            </span>
            <SearchField
              label="Filter the lines"
              value={query}
              placeholder="Words anywhere in a line: host=nas, error, session"
              onChange={setQuery}
            />
          </div>
          <Select
            label="Module"
            layout="stacked"
            value={module}
            onChange={setModule}
            options={[
              { value: "all", label: `All modules (${modules.length})` },
              ...modules.map((m) => ({
                value: m.target,
                label: `${shortTarget(m.target)} · ${m.count}`,
              })),
            ]}
          />
          <Segmented
            label="Long lines"
            value={wrap ? "wrap" : "cut"}
            onChange={(v) => setWrap(v === "wrap")}
            options={[
              { value: "wrap", label: "Wrap" },
              { value: "cut", label: "One line each" },
            ]}
          />
        </div>
      </Panel>
      {first && lastLine && (
        <p className={styles.summary} aria-live="polite">
          <span>
            {all.length} lines · {clockOf(first.at).time} to {clockOf(lastLine.at).time}
          </span>
          {counts.error ? <span className={styles.lv_red}>{counts.error} errors</span> : null}
          {counts.warn ? <span className={styles.lv_ochre}>{counts.warn} warnings</span> : null}
          {shown.length !== all.length && <span>{shown.length} match</span>}
          {follow && connected && <span className={styles.live}>Following</span>}
        </p>
      )}
      <Panel className={styles.panel} data-stale={log.isPlaceholderData || undefined}>
        {!connected && !log.data ? (
          <EmptyState>The agent is not connected, so its log cannot be read now.</EmptyState>
        ) : log.isPending ? (
          <Loading label="Reading the log from the host" />
        ) : log.isError ? (
          <LoadError error={log.error} onRetry={() => void log.refetch()} />
        ) : all.length === 0 ? (
          <EmptyState>Nothing at this level. Choose a less severe level to see more.</EmptyState>
        ) : shown.length === 0 ? (
          <EmptyState>No line matches the filter.</EmptyState>
        ) : (
          <LogList lines={shown} query={query} wrap={wrap} />
        )}
      </Panel>
    </div>
  );
}
