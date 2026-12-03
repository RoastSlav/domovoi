/** Small shared pieces of the Operator area: the scope chip and times. */
import type { Schemas } from "../../api/client";
import { Chip } from "../../ui/kit";
import type { IconName } from "../../ui/icons";
import { hostIcon } from "../hosts/tone";
import { useHostList } from "../hosts/queries";
import { relativeTime, scopeLabel } from "./tone";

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
