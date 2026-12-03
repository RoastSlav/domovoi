/** The second half of the settings groups: work limits, alert sources, data and the hub itself. */
import type { GroupSpec } from "./spec";

export const MORE_GROUPS: GroupSpec[] = [
  {
    id: "work",
    title: "Incidents & actions",
    icon: "incidents",
    blurb: "Incidents, operations, permits, packages",
    sections: [
      {
        id: "incidents",
        title: "Incidents",
        fields: [
          { path: "incidents.confirm_runs", label: "Failing runs before opening", kind: "number" },
          { path: "incidents.grouping_window", label: "Group signals within", kind: "duration" },
          { path: "incidents.reopen_window", label: "Reopen within", kind: "duration" },
          { path: "incidents.default_ttl", label: "Resolve when silent for", kind: "duration" },
        ],
      },
      {
        id: "operations",
        title: "Operations",
        fields: [
          { path: "orchestration.enabled", label: "Investigate new incidents", kind: "bool" },
          { path: "orchestration.max_running", label: "Working at once", kind: "number" },
          { path: "orchestration.approval_ttl", label: "An approval waits", kind: "duration" },
          { path: "orchestration.question_timeout", label: "A question waits", kind: "duration" },
          { path: "orchestration.agent_wait_limit", label: "Wait for an agent", kind: "duration" },
          {
            path: "orchestration.loop_guard_per_hour",
            label: "Same skill per hour",
            kind: "number",
          },
          {
            path: "orchestration.budgets.executions",
            label: "Actions per operation",
            kind: "number",
          },
          {
            path: "orchestration.budgets.model_turns",
            label: "Model turns per operation",
            kind: "number",
          },
          { path: "orchestration.budgets.wall_time", label: "Longest operation", kind: "duration" },
        ],
      },
      {
        id: "permits",
        title: "Acting alone",
        intro: "Limits on what policy rules may let Domovoi do without asking.",
        fields: [
          { path: "policy.max_permits_per_hour", label: "Permits per hour", kind: "number" },
          { path: "policy.permit_ttl", label: "A permit lasts", kind: "duration" },
          {
            path: "policy.circuit_failures",
            label: "Failures that suspend a rule",
            kind: "number",
          },
          { path: "policy.circuit_window", label: "Counted within", kind: "duration" },
          { path: "policy.shadow", label: "Record what shadow rules would decide", kind: "bool" },
        ],
      },
      {
        id: "packages",
        title: "Packages",
        intro: "Signing keys are set in hub.toml only.",
        fields: [
          { path: "packages.enabled", label: "Allow packages", kind: "bool" },
          { path: "packages.approval_window", label: "An approval lasts", kind: "duration" },
          { path: "packages.max_artifacts", label: "Archives kept", kind: "number" },
          {
            path: "packages.job_history_days",
            label: "Keep finished jobs",
            kind: "number",
            unit: "days",
          },
        ],
      },
    ],
  },
  {
    id: "sources",
    title: "Alert sources",
    icon: "plug",
    blurb: "Webhooks, probes, heartbeat",
    sections: [
      {
        id: "webhooks",
        title: "Webhooks",
        intro: "Other tools that raise incidents here, each at its own address.",
        extra: "webhooks",
        fields: [],
      },
      {
        id: "probes",
        title: "Probes",
        intro: "Addresses the hub checks itself.",
        extra: "probes",
        fields: [],
      },
      {
        id: "heartbeat",
        title: "Heartbeat",
        intro: "A dead man's switch the hub pings while it is healthy.",
        extra: "test-heartbeat",
        fields: [
          { path: "heartbeat.url", label: "URL to ping", kind: "secret" },
          { path: "heartbeat.interval", label: "Ping every", kind: "duration" },
        ],
      },
    ],
  },
  {
    id: "data",
    title: "Data & backups",
    icon: "disk",
    blurb: "Backups, retention, metrics, secrets",
    sections: [
      {
        id: "backups",
        title: "Backups",
        intro: "Taken every night at 04:00. Restoring is done from the command line.",
        extra: "backups",
        fields: [
          { path: "backup.keep", label: "Backups kept", kind: "number" },
          { path: "backup.keep_pre_migrate", label: "Before-upgrade backups kept", kind: "number" },
          { path: "backup.dir", label: "Folder", kind: "text", wide: true },
        ],
      },
      {
        id: "retention",
        title: "How long data is kept",
        intro: "The audit log is never trimmed.",
        extra: "retention",
        fields: [],
      },
      {
        id: "metrics",
        title: "Metrics",
        fields: [{ path: "metrics.token", label: "Scraper token", kind: "secret" }],
      },
      {
        id: "secrets",
        title: "Exposed secrets",
        intro: "Each name stays an advisory until you remove it here.",
        fields: [{ path: "secrets.exposed", label: "Names", kind: "list", wide: true }],
      },
    ],
  },
  {
    id: "about",
    title: "About",
    icon: "info",
    blurb: "Version and updates",
    sections: [
      {
        id: "updates",
        title: "Version and updates",
        extra: "updates",
        fields: [{ path: "updates.check", label: "Look for new releases", kind: "bool" }],
      },
    ],
  },
];
