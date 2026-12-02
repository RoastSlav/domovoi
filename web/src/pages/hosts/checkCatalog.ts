/**
 * What each built-in check watches, in plain words, and the settings a person may change: the
 * threshold keys with their units, ranges and the agent's defaults, and the shortest interval.
 * The keys, ranges and minimum intervals mirror what the agent and the hub accept, so the editor
 * can refuse a bad value before saving. A check the catalogue does not know is still listed.
 */
import type { IconName } from "../../ui/icons";
import { CHECKS } from "./checkData";

/** A number threshold. `falls` says the reading gets worse as it goes down (free, available). */
export type NumberSetting = {
  kind: "number";
  key: string;
  label: string;
  unit: string;
  min: number;
  max: number;
  whole?: boolean;
  /** The agent's value when nothing is set; null means off unless set. */
  fallback: number | null;
  help: string;
};

/** A list of names, such as units or mount points. */
export type ListSetting = {
  kind: "list";
  key: string;
  label: string;
  placeholder: string;
  help: string;
  /** Where suggestions come from on this host. */
  suggest?: "mounts" | "services";
};

/** Per-mount free-space levels for `disk.free`. */
export type MountsSetting = { kind: "mounts"; key: string; label: string; help: string };

/** One setting a check takes. */
export type Setting = NumberSetting | ListSetting | MountsSetting;

/** A warning and critical pair drawn together on one scale. */
export type Scale = {
  warning: string;
  critical?: string;
  falls: boolean;
  /** The end of the scale, in the setting's unit. */
  top: number;
  /** The fact this check reports, to mark the current reading on the scale. */
  fact?: (key: string) => boolean;
};

/** A built-in check. */
export type CheckInfo = {
  key: string;
  title: string;
  group: GroupId;
  watches: string;
  minInterval: number;
  settings: Setting[];
  scale?: Scale;
};

/** The groups checks are shown in, in this order. */
export const GROUPS = [
  { id: "storage", label: "Storage", icon: "disk" },
  { id: "memory", label: "Memory", icon: "memory" },
  { id: "heat", label: "Temperature", icon: "thermometer" },
  { id: "power", label: "Power", icon: "battery" },
  { id: "services", label: "Services", icon: "settings" },
  { id: "containers", label: "Containers", icon: "hostContainer" },
  { id: "hardware", label: "Kernel and hardware", icon: "cpu" },
  { id: "security", label: "Security", icon: "lock" },
  { id: "system", label: "Reboots and updates", icon: "refresh" },
  { id: "other", label: "Other checks", icon: "gauge" },
] as const satisfies ReadonlyArray<{ id: string; label: string; icon: IconName }>;

/** A group's id. */
export type GroupId = (typeof GROUPS)[number]["id"];

const BY_KEY = new Map(CHECKS.map((c) => [c.key, c]));

/** What the catalogue knows about check `key`; a stand-in for one it does not know. */
export function checkInfo(key: string): CheckInfo {
  return (
    BY_KEY.get(key) ?? {
      key,
      title: key,
      group: "other",
      watches: key.startsWith("probe.")
        ? "A probe the hub runs."
        : "A check this page has no words for.",
      minInterval: 10,
      settings: [],
    }
  );
}
