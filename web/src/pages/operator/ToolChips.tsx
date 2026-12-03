/**
 * The reads an answer made, as small chips. Identical reads (same tool, same arguments, same
 * outcome) share one chip with a count. Hovering, focusing or tapping a chip opens its
 * details: what it asked and, for a failed read, why it failed.
 */
import { useId, useState, type KeyboardEvent } from "react";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { toolName } from "./tone";
import styles from "./ToolChips.module.css";

type Tool = Schemas["MessageToolDto"];

/** One chip's worth of reads: the first of a kind and how many there were. */
export type ToolGroup = { tool: Tool; count: number };

/** Collapses identical reads, keeping the order each kind first appeared in. */
export function groupTools(tools: Tool[]): ToolGroup[] {
  const groups = new Map<string, ToolGroup>();
  for (const tool of tools) {
    const key = JSON.stringify([tool.tool, tool.detail ?? "", tool.failed, tool.reason ?? ""]);
    const seen = groups.get(key);
    if (seen) seen.count += 1;
    else groups.set(key, { tool, count: 1 });
  }
  return [...groups.values()];
}

function Chip({ group, host }: { group: ToolGroup; host: string | null }) {
  const { tool, count } = group;
  const [open, setOpen] = useState(false);
  const tipId = useId();
  const name = `${toolName(tool.tool)}${host ? ` on ${host}` : ""}`;
  const reason = tool.reason ?? "no reason was recorded for this older answer";
  const said = [
    tool.detail ? `Asked ${tool.detail}.` : "",
    tool.failed ? `Failed: ${reason}.` : "Done.",
    count > 1 ? `Ran ${count} times with the same arguments.` : "",
  ]
    .filter(Boolean)
    .join(" ");
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape" && open) {
      event.stopPropagation();
      setOpen(false);
    }
  };
  return (
    <li className={styles.item}>
      <button
        type="button"
        className={tool.failed ? styles.chipFailed : styles.chip}
        aria-expanded={open}
        aria-describedby={tipId}
        onClick={() => setOpen((was) => !was)}
        onBlur={() => setOpen(false)}
        onKeyDown={onKeyDown}
      >
        <span className={styles.name}>{name}</span>
        {count > 1 && <span className={styles.count}>×{count}</span>}
        <Icon
          name={tool.failed ? "close" : "ok"}
          size={12}
          label={tool.failed ? "failed" : "done"}
        />
      </button>
      <span id={tipId} className="visually-hidden">
        {said}
      </span>
      <span aria-hidden="true" className={styles.tip}>
        <strong>{name}</strong>
        {tool.detail && (
          <span>
            <span className={styles.label}>Asked </span>
            {tool.detail}
          </span>
        )}
        {tool.failed ? (
          <span className={styles.why}>
            <span className={styles.label}>Failed </span>
            {reason}
          </span>
        ) : (
          <span className={styles.done}>Done</span>
        )}
        {count > 1 && (
          <span className={styles.label}>Ran {count} times with the same arguments.</span>
        )}
      </span>
    </li>
  );
}

/** The quiet chip for an answer that read nothing, with where it came from in its details. */
function NoReads({ note }: { note: string }) {
  const [open, setOpen] = useState(false);
  const tipId = useId();
  return (
    <li className={styles.item}>
      <button
        type="button"
        className={styles.chipQuiet}
        aria-expanded={open}
        aria-describedby={tipId}
        onClick={() => setOpen((was) => !was)}
        onBlur={() => setOpen(false)}
        onKeyDown={(event) => {
          if (event.key === "Escape" && open) {
            event.stopPropagation();
            setOpen(false);
          }
        }}
      >
        <Icon name="info" size={12} />
        <span className={styles.name}>No host read</span>
      </button>
      <span id={tipId} className="visually-hidden">
        {note}
      </span>
      <span aria-hidden="true" className={styles.tip}>
        {note}
      </span>
    </li>
  );
}

/**
 * The chips, or nothing when the answer read nothing and has no note. `note` is the hub's
 * line saying an answer read nothing; it shows as one quiet chip.
 */
export function ToolChips({
  tools,
  host,
  note = null,
}: {
  tools: Tool[];
  host: string | null;
  note?: string | null;
}) {
  if (tools.length === 0 && !note) return null;
  return (
    <ul className={styles.tools} aria-label="Reads made for this answer">
      {groupTools(tools).map((group, index) => (
        <Chip key={`${group.tool.tool}-${index}`} group={group} host={host} />
      ))}
      {tools.length === 0 && note && <NoReads note={note} />}
    </ul>
  );
}
