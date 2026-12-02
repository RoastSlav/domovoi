/** Hosts as choices in a select, each with its machine icon, so a host reads the same everywhere. */
import type { Schemas } from "../../api/client";
import type { Option } from "../../ui/fields";
import { hostIcon } from "./tone";

type Host = Schemas["HostDto"];

/** One host as a choice, by `value` (its name unless given). */
export function hostOption<T extends string = string>(host: Host, value?: T): Option<T> {
  return { value: (value ?? host.name) as T, label: host.name, icon: hostIcon(host) };
}

/** The choice that stands for every host. */
export function everyHost<T extends string = string>(value: T, label = "Every host"): Option<T> {
  return { value, label, icon: "hosts" };
}

/** A host known only by name (from a list of items), with its icon when the host list has it. */
export function namedHostOption(name: string, hosts: readonly Host[]): Option<string> {
  const host = hosts.find((h) => h.name === name);
  return host ? hostOption(host) : { value: name, label: name, icon: "hostTower" };
}
