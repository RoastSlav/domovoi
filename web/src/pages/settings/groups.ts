/** The groups of the settings page, in the order of the left list. */
import { MORE_GROUPS } from "./groupsMore";
import { providerFields, type GroupSpec } from "./spec";

export const GROUPS: GroupSpec[] = [
  {
    id: "hub",
    title: "Hub",
    icon: "home",
    blurb: "Name, time zone, addresses",
    sections: [
      {
        id: "identity",
        title: "This hub",
        fields: [
          { path: "hub.name", label: "Name", kind: "text", placeholder: "domovoi" },
          {
            path: "hub.timezone",
            label: "Time zone",
            kind: "text",
            placeholder: "Europe/Sofia",
            help: "Quiet hours, the digest and day boundaries use it.",
          },
        ],
      },
      {
        id: "web",
        title: "Web address",
        fields: [
          { path: "web.public_url", label: "Public URL", kind: "url", wide: true },
          {
            path: "web.trusted_proxies",
            label: "Trusted reverse proxies",
            kind: "list",
            placeholder: "10.0.0.2",
            wide: true,
          },
        ],
      },
      {
        id: "agents",
        title: "Agents",
        intro: "Where agents connect, and how the hub tells a silent host from its own network.",
        fields: [
          {
            path: "agent_server.public_url",
            label: "Address agents dial",
            kind: "url",
            wide: true,
          },
          { path: "agent_server.heartbeat", label: "Heartbeat every", kind: "duration" },
          { path: "agent_server.self_check", label: "Outside address to check", kind: "text" },
        ],
      },
    ],
  },
  {
    id: "notifications",
    title: "Notifications",
    icon: "bell",
    blurb: "Discord, digest, quiet hours",
    sections: [
      {
        id: "discord",
        title: "Discord",
        extra: "test-discord",
        fields: [
          { path: "discord.enabled", label: "Run the bot", kind: "bool" },
          { path: "discord.bot_token", label: "Bot token", kind: "secret" },
          { path: "discord.channel_id", label: "Channel ID", kind: "text", placeholder: "1234…" },
          {
            path: "discord.allowed_user_ids",
            label: "Who may press buttons",
            kind: "ids",
            wide: true,
          },
          { path: "discord.webhook_url", label: "Digest webhook", kind: "secret" },
        ],
      },
      {
        id: "digest",
        title: "Daily digest",
        extra: "digest",
        fields: [
          { path: "notify.digest.enabled", label: "Send the daily digest", kind: "bool" },
          { path: "notify.digest.time", label: "Sent at", kind: "time" },
        ],
      },
      {
        id: "quiet",
        title: "Quiet hours and reminders",
        intro: "Warnings wait for quiet hours to end. Critical alerts are always sent.",
        fields: [
          { path: "notify.quiet_hours.start", label: "Quiet from", kind: "time" },
          { path: "notify.quiet_hours.end", label: "Quiet until", kind: "time" },
          { path: "notify.renotify.warning", label: "Remind of a warning every", kind: "duration" },
          {
            path: "notify.renotify.critical",
            label: "Remind of a critical every",
            kind: "duration",
          },
        ],
      },
    ],
  },
  {
    id: "models",
    title: "Models",
    icon: "operatorNav",
    blurb: "Providers, triage, spending",
    sections: [
      {
        id: "primary",
        title: "Model",
        extra: "test-llm-primary",
        fields: providerFields("llm.primary"),
      },
      {
        id: "triage",
        title: "Triage and spending",
        extra: "usage",
        fields: [
          { path: "triage.enabled", label: "Triage new incidents", kind: "bool" },
          {
            path: "triage.monthly_budget_usd",
            label: "Monthly budget",
            kind: "number",
            unit: "USD",
          },
          { path: "triage.per_hour_runs", label: "Runs per hour", kind: "number" },
          { path: "triage.reserved_for_incidents", label: "Kept for incidents", kind: "number" },
          { path: "triage.concurrency", label: "Runs at once", kind: "number" },
          { path: "triage.cache_days", label: "Reuse a report for", kind: "number", unit: "days" },
          { path: "triage.per_run.tool_calls", label: "Tool calls per run", kind: "number" },
          { path: "triage.per_run.seconds", label: "Seconds per run", kind: "number" },
        ],
      },
      {
        id: "secondary",
        title: "Fallback model",
        intro: "Used when the main model fails. Leave the provider empty to have none.",
        extra: "test-llm-secondary",
        fields: providerFields("llm.secondary"),
      },
    ],
  },
  ...MORE_GROUPS,
];
