/** The groups of the settings page, in the order of the left list. */
import { MORE_GROUPS } from "./groupsMore";
import { providerFields, type GroupSpec } from "./spec";

export const GROUPS: GroupSpec[] = [
  {
    id: "hub",
    title: "Hub",
    icon: "home",
    blurb: "Name, time zone, address",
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
    blurb: "Discord, Telegram, digest",
    sections: [
      {
        id: "discord",
        title: "Discord bot",
        intro: "Posts incidents to a channel, with buttons to approve and answer.",
        extra: "test-discord",
        toggle: "discord.enabled",
        offNote: "Off. Nothing is posted to Discord and no one can approve from chat.",
        needs: ["discord.bot_token", "discord.channel_id", "discord.allowed_user_ids"],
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
        ],
      },
      {
        id: "discord-webhook",
        title: "Discord webhook",
        extra: "test-discord-webhook",
        intro:
          "Posts the digest and notices through a webhook. When set, the bot no longer posts them.",
        fields: [
          {
            path: "discord.webhook_url",
            label: "Webhook URL",
            kind: "secret",
            help: "From the channel's settings: Integrations, Webhooks, Copy webhook URL.",
          },
        ],
      },
      {
        id: "telegram",
        title: "Telegram bot",
        intro: "Posts incidents to a chat, with buttons to approve and answer.",
        extra: "test-telegram",
        toggle: "telegram.enabled",
        offNote: "Off. Nothing is posted to Telegram and no one can approve from chat.",
        needs: ["telegram.bot_token", "telegram.chat_id", "telegram.allowed_user_ids"],
        fields: [
          { path: "telegram.enabled", label: "Run the Telegram bot", kind: "bool" },
          {
            path: "telegram.bot_token",
            label: "Telegram bot token",
            kind: "secret",
            help: "Create the bot with @BotFather and copy its token.",
          },
          {
            path: "telegram.chat_id",
            label: "Chat ID",
            kind: "text",
            placeholder: "-1001234567890",
            help: "Add the bot to the group, then message @getidsbot there. Groups have negative ids.",
          },
          {
            path: "telegram.allowed_user_ids",
            label: "Who may press buttons",
            kind: "ids",
            wide: true,
            help: "Numeric user ids, not @names. @userinfobot shows yours.",
          },
        ],
      },
      {
        id: "notifiers",
        title: "Webhooks and Matrix",
        intro: "Sends incidents to other tools and to a Matrix room.",
        extra: "notifiers",
        fields: [],
      },
      {
        id: "digest",
        title: "Daily digest",
        intro: "One message each morning with what happened and what is still open.",
        extra: "digest",
        toggle: "notify.digest.enabled",
        offNote: "Off. No daily summary is sent.",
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
    blurb: "Usage, providers, triage",
    sections: [
      {
        id: "usage",
        title: "This month",
        intro: "What the model was asked to do and what it cost, by UTC calendar day.",
        extra: "usage",
        fields: [],
      },
      {
        id: "prices",
        title: "Prices",
        intro:
          "A call is priced by what the provider says it cost, then by the provider's own price list, then by the public list, and last by the backup price on each model.",
        fields: [
          {
            path: "llm.public_prices",
            label: "Download the public price list",
            kind: "bool",
            help: "Once a day from GitHub (LiteLLM's list). It prices the Anthropic and OpenAI APIs, which publish no prices of their own.",
          },
        ],
      },
      {
        id: "primary",
        title: "Model",
        extra: "test-llm-primary",
        fields: providerFields("llm.primary"),
      },
      {
        id: "triage",
        title: "Triage and spending",
        intro: "The model reads each new incident and writes what it thinks is wrong.",
        toggle: "triage.enabled",
        keepLimitsVisible: true,
        offNote: "Off. New incidents wait for you without a report from the model.",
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
          {
            path: "triage.per_run.seconds",
            label: "Seconds per run",
            kind: "number",
            unit: "seconds",
            help: "The whole run: every model call, tool call and fallback together. Default 600. Each single call also stops at One call at most, on the Model card.",
          },
          {
            path: "triage.per_run.output_tokens",
            label: "Output tokens per turn",
            kind: "number",
            unit: "tokens",
            help: "The longest answer one model turn may write, reasoning included. Default 8000, at most 16000; a turn that runs out is retried with more.",
          },
          {
            path: "triage.per_run.total_tokens",
            label: "Output tokens per run",
            kind: "number",
            unit: "tokens",
            help: "Everything one run may ask the model to write, retries included. Empty means enough for every turn.",
          },
          {
            path: "triage.per_run.prompt_bytes",
            label: "Largest prompt",
            kind: "number",
            unit: "KiB",
            scale: 1024,
            help: "The most one model call is sent; old tool results are shortened first. Default 128 KiB.",
          },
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
