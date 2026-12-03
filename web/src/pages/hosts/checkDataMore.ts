/** The built-in service, container, hardware, security and reboot checks. See checkCatalog. */
import type { CheckInfo, NumberSetting } from "./checkCatalog";

const restarts: NumberSetting = {
  kind: "number",
  key: "restarts",
  label: "Restarts in an hour",
  unit: "restarts",
  min: 1,
  max: 1000,
  whole: true,
  fallback: 3,
  help: "Warn when it restarted at least this many times within one hour.",
};

/** The checks after storage, memory, temperature and power. */
export const MORE_CHECKS: CheckInfo[] = [
  {
    key: "unit.watch",
    title: "Watched services",
    group: "services",
    watches: "Services you list must stay running and must not keep restarting.",
    minInterval: 10,
    settings: [
      {
        kind: "list",
        key: "units",
        label: "Services to watch",
        placeholder: "nginx.service",
        help: "Nothing listed means this check does nothing.",
        suggest: "services",
      },
      {
        kind: "list",
        key: "critical",
        label: "Critical when down",
        placeholder: "postgresql.service",
        help: "Of the watched services, the ones whose failure is critical, not a warning.",
        suggest: "services",
      },
      restarts,
    ],
  },
  {
    key: "unit.failed",
    title: "Failed services",
    group: "services",
    watches: "Any systemd unit in the failed state.",
    minInterval: 10,
    settings: [],
  },
  {
    key: "container.expected_down",
    title: "Missing containers",
    group: "containers",
    watches:
      "A stack container seen running twice is expected; it warns when one is gone or stopped.",
    minInterval: 10,
    settings: [],
  },
  {
    key: "container.unhealthy",
    title: "Unhealthy containers",
    group: "containers",
    watches: "A container whose own health check fails.",
    minInterval: 10,
    settings: [],
  },
  {
    key: "container.restart_loop",
    title: "Restarting containers",
    group: "containers",
    watches: "A container that keeps restarting.",
    minInterval: 10,
    settings: [restarts],
  },
  {
    key: "container.new",
    title: "New containers",
    group: "containers",
    watches: "A container started outside any stack. Throwaway --rm containers never count.",
    minInterval: 10,
    settings: [],
  },
  {
    key: "kernel.errors",
    title: "Kernel errors",
    group: "hardware",
    watches: "Hardware and memory errors in the kernel log: disk I/O errors, out-of-memory kills.",
    minInterval: 10,
    settings: [],
  },
  {
    key: "smart.health",
    title: "Disk health (SMART)",
    group: "hardware",
    watches:
      "Growing bad-sector and error counters, failed self-assessments, worn or hot NVMe drives. Needs smartctl.",
    minInterval: 300,
    settings: [],
  },
  ...securityChecks(),
  {
    key: "system.reboot",
    title: "Reboots",
    group: "system",
    watches: "Notes each time the host restarts, and reports its uptime.",
    minInterval: 60,
    settings: [],
  },
  {
    key: "system.reboot_required",
    title: "Reboot needed",
    group: "system",
    watches: "Installed updates that wait for a reboot (Debian and Ubuntu).",
    minInterval: 60,
    settings: [],
  },
];

function securityChecks(): CheckInfo[] {
  const plain = (key: string, title: string, watches: string): CheckInfo => ({
    key,
    title,
    group: "security",
    watches,
    minInterval: 10,
    settings: [],
  });
  return [
    plain(
      "security.ssh_login",
      "SSH logins",
      "Every successful SSH login: a warning from the internet, a note from the local network.",
    ),
    plain("security.sudo_failure", "Failed sudo", "Wrong passwords given to sudo."),
    plain(
      "security.new_port",
      "New listening ports",
      "Something started listening on a port. Ports you accept become known conditions.",
    ),
    plain(
      "security.listener_gone",
      "Ports that went away",
      "A port that was listening is gone two runs in a row.",
    ),
    {
      ...plain("security.fail2ban", "fail2ban bans", "A fail2ban jail that bans a lot."),
      minInterval: 60,
      settings: [
        {
          kind: "list",
          key: "jails",
          label: "Jails to read",
          placeholder: "sshd",
          help: "Nothing listed means this check does nothing.",
        },
        {
          kind: "number",
          key: "bans_per_hour",
          label: "Note over",
          unit: "bans an hour",
          min: 1,
          max: 100_000,
          whole: true,
          fallback: 20,
          help: "Bans in the last hour across a jail.",
        },
      ],
    },
  ];
}
