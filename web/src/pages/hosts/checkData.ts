/** The built-in checks, as the agent defines them. Words and limits only; see checkCatalog. */
import type { CheckInfo, NumberSetting } from "./checkCatalog";
import { MORE_CHECKS } from "./checkDataMore";

const pct = (key: string, label: string, fallback: number | null, help: string): NumberSetting => ({
  kind: "number",
  key,
  label,
  unit: "%",
  min: 0,
  max: 100,
  fallback,
  help,
});

/** Every built-in check the catalogue describes. */
export const CHECKS: CheckInfo[] = [
  {
    key: "disk.free",
    title: "Free disk space",
    group: "storage",
    watches:
      "Free space on every real filesystem, and disks the kernel remounted read-only after errors.",
    minInterval: 60,
    scale: { warning: "warning_free_pct", critical: "critical_free_pct", falls: true, top: 100 },
    settings: [
      pct("warning_free_pct", "Warn below", 15, "Free space, as a share of the disk."),
      pct("critical_free_pct", "Critical below", 6, "Must be at or below the warning level."),
      {
        kind: "number",
        key: "floor_free_gib",
        label: "Never warn with at least",
        unit: "GiB free",
        min: 0,
        max: 1_000_000,
        fallback: 0,
        help: "Big disks: this much free silences the warning, never the critical. 0 is off.",
      },
      {
        kind: "mounts",
        key: "mounts",
        label: "Per disk",
        help: "Different levels for one mount point.",
      },
      {
        kind: "list",
        key: "ignore",
        label: "Skip these mount points",
        placeholder: "/mnt/backup",
        help: "Mount points this check leaves alone.",
        suggest: "mounts",
      },
    ],
  },
  {
    key: "memory.available",
    title: "Available memory",
    group: "memory",
    watches: "Memory programs can still get, and how much swap is in use.",
    minInterval: 10,
    settings: [
      {
        kind: "number",
        key: "warning_available_gib",
        label: "Warn below",
        unit: "GiB available",
        min: 0,
        max: 4096,
        fallback: 1.5,
        help: "Available memory, in GiB.",
      },
      {
        kind: "number",
        key: "critical_available_gib",
        label: "Critical below",
        unit: "GiB available",
        min: 0,
        max: 4096,
        fallback: null,
        help: "Off unless set. Must be at or below the warning level.",
      },
      pct("warning_swap_used_pct", "Warn when swap use is over", 50, "Share of swap in use."),
    ],
  },
  {
    key: "temperature.cpu",
    title: "CPU temperature",
    group: "heat",
    watches: "The hottest CPU sensor.",
    minInterval: 10,
    scale: {
      warning: "warning_c",
      critical: "critical_c",
      falls: false,
      top: 110,
      fact: (k) => k === "temperature.cpu.max_c",
    },
    settings: [
      { ...pct("warning_c", "Warn at", 88, "Degrees Celsius."), unit: "°C", max: 150 },
      {
        ...pct("critical_c", "Critical at", 95, "At or above the warning level."),
        unit: "°C",
        max: 150,
      },
    ],
  },
  {
    key: "power.supply",
    title: "Power and battery",
    group: "power",
    watches:
      "Mains power, battery charge and health. Running on battery is critical at once. Desktops without a battery report nothing.",
    minInterval: 10,
    scale: { warning: "low_battery_pct", falls: true, top: 100 },
    settings: [
      pct("low_battery_pct", "Critical below", 30, "Battery charge while running on battery."),
      pct(
        "charge_limit_pct",
        "Expected charge limit",
        null,
        "Warn when the battery's charge limit is not this value. Off unless set.",
      ),
    ],
  },
  ...MORE_CHECKS,
];
