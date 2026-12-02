/** Small shared pieces of the Operator area: the scope chip, times and the reads made. */
import type { Schemas } from "../../api/client";
import { Chip } from "../../ui/kit";
import { Icon, type IconName } from "../../ui/icons";
import { hostIcon } from "../hosts/tone";
import { useHostList } from "../hosts/queries";
import { relativeTime, scopeLabel, toolName } from "./tone";
import styles from "./bits.module.css";

/** The icon of what a conversation is about: the fleet, or the host's own machine. */
export function useScopeIcon(): (scope: Schemas["ScopeDto"]) => IconName {
  const hosts = useHostList();
  return (scope) => {
    if (scope.kind === "global") return "hosts";
    const host = hosts.data?.find((h) => h.name === scope.host_name);
    return host ? hostIcon(host) : "hostTower";
  };
}

/** Names what a conversation is about: all hosts, or one host. */
export function ScopeChip({ scope }: { scope: Schemas["ScopeDto"] }) {
  const iconOf = useScopeIcon();
  return <Chip icon={iconOf(scope)}>{scopeLabel(scope)}</Chip>;
}

/** A relative time with the exact time on the element. */
export function When({ at }: { at: string }) {
  return <time dateTime={at}>{relativeTime(at)}</time>;
}

/** The reads an answer made, one small chip each; a failed one is red with a cross. */
export function ToolChips({
  tools,
  host,
}: {
  tools: Schemas["MessageToolDto"][];
  host: string | null;
}) {
  if (tools.length === 0) {
    return null;
  }
  return (
    <ul className={styles.tools} aria-label="Reads made for this answer">
      {tools.map((t, index) => (
        <li key={`${t.tool}-${index}`} className={t.failed ? styles.toolFailed : styles.tool}>
          <span>
            {toolName(t.tool)}
            {host ? ` on ${host}` : ""}
          </span>
          <Icon name={t.failed ? "close" : "ok"} size={12} label={t.failed ? "failed" : "done"} />
        </li>
      ))}
    </ul>
  );
}
