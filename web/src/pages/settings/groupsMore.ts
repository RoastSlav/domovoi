/** The second half of the settings groups: work limits, alert sources, data and the hub itself. */
import type { GroupSpec } from "./spec";

export const MORE_GROUPS: GroupSpec[] = [
  {
    id: "work",
    title: "Incidents & actions",
    icon: "incidents",
    blurb: "Operations and limits",
    sections: [
      {
        id: "incidents",
        title: "Incidents",
        fields: [
          { path: "incidents.confirm_runs", label: "Failing runs before opening", kind: "number" },
          { path: "incidents.grouping_window", label: "Group signals within", kind: "duration" },
          {
            path: "incidents.group_bursts",
            label: "Problems that start together are one incident",
            kind: "bool",
          },
          { path: "incidents.burst_window", label: "Gather a burst within", kind: "duration" },
          { path: "incidents.reopen_window", label: "Reopen within", kind: "duration" },
          { path: "incidents.default_ttl", label: "Resolve when silent for", kind: "duration" },
        ],
      },
      {
        id: "operations",
        title: "Operations",
        intro: "Domovoi works an incident through: it gathers evidence and proposes actions.",
        toggle: "orchestration.enabled",
        keepLimitsVisible: true,
        offNote: "Off. Domovoi does not start work on incidents by itself.",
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
          {
            path: "orchestration.budgets.evidence_requests",
            label: "Reads per operation",
            kind: "number",
          },
          { path: "orchestration.budgets.cycles", label: "Repair rounds", kind: "number" },
          {
            path: "orchestration.budgets.tokens",
            label: "Model tokens per operation",
            kind: "number",
            unit: "tokens",
          },
          {
            path: "orchestration.budgets.cost_micros",
            label: "Spend per operation",
            kind: "number",
            unit: "USD",
            scale: 1_000_000,
            help: "The most one operation may spend on the model. No limit by default.",
          },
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
        ],
      },
      {
        id: "shadow",
        title: "Shadow rules",
        intro: "Rules in shadow decide nothing. The hub records what they would have decided.",
        toggle: "policy.shadow",
        offNote: "Off. Shadow rules are not tried, so the Policy page has nothing to compare.",
        fields: [{ path: "policy.shadow", label: "Record decisions", kind: "bool" }],
      },
      {
        id: "packages",
        title: "Packages",
        intro:
          "Signed bundles of skills installed on hosts. Signing keys are set in hub.toml only.",
        toggle: "packages.enabled",
        offNote: "Off. No package can be installed and installed skills stay switched off.",
        fields: [
          { path: "packages.enabled", label: "Allow packages", kind: "bool" },
          { path: "packages.approval_window", label: "An approval lasts", kind: "duration" },
          { path: "packages.max_artifacts", label: "Archives kept", kind: "number" },
          {
            path: "packages.max_artifact_bytes",
            label: "Largest archive",
            kind: "number",
            unit: "MiB",
            scale: 1_048_576,
            help: "The biggest package accepted on import. Default 20 MiB, at most 256 MiB.",
          },
          {
            path: "packages.max_store_bytes",
            label: "Space for archives",
            kind: "number",
            unit: "MiB",
            scale: 1_048_576,
            help: "The most room kept packages may take. Default 512 MiB.",
          },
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
    blurb: "Webhooks, probes",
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
    blurb: "Backups, retention",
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
        extraWhenOff: true,
        toggle: "updates.check",
        offNote: "Off. The hub does not look for new releases by itself; Check now still works.",
        fields: [{ path: "updates.check", label: "Look for new releases", kind: "bool" }],
      },
    ],
  },
];
