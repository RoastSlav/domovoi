# Introduction

Domovoi is a self-hosted overseer for your servers. It watches hosts with built-in checks and the alerts you already have, groups what it sees into incidents, asks an LLM of your choice to triage each one with read-only tools, and talks to you in a Discord thread per incident. By default nothing runs on a host without a person approving it. Two capabilities, restarting a service and blocking a network source, can be switched to run unattended; that needs an opt-in on both the hub and the host.

It is named after the domovoi, the Slavic household spirit who quietly keeps a home in order.

> **Domovoi 0.1.x is a beta.** It is tested, but it has had little time on real servers. Expect rough edges, run it first on machines where a mistake is cheap, and keep backups. Know the limits: no platform is release-tested yet, so privileged helper writes need a per-host opt-in (`allow_write_groups_on_untested`); there is one admin account, which allowlisted Discord users act as; the hub and agent must run the same protocol `major.minor` ([upgrading](install/upgrading.md)); and CI's real-systemd coverage is one Ubuntu 24.04 x86_64 runner. The [security model](security.md) has the detail. Report problems on the [issue tracker](https://github.com/RoastSlav/domovoi/issues).

## Who it is for

- Homelab and small self-hosting setups: one to a handful of Linux machines running Docker and systemd services.
- People who currently glue together cron scripts, a chat webhook and maybe an LLM call, and want one tool that does it properly and safely.

## What it is not

- Not a metrics database or dashboard. Keep Grafana, Netdata or Beszel for graphs. Domovoi exposes its own `/metrics`.
- Not an autonomous agent. The model proposes; you approve. Only a service restart and a network block can be set up to run without you, with an opt-in on the hub and on the host.

## When to use it

Domovoi fits when you run a few machines yourself and want to hear about problems that matter, with an explanation and a safe way to fix the common ones, without watching dashboards. It is a good fit if:

- you already have alerts, but each one means logging in to find out what happened;
- you have cron scripts that check things and post to a chat, and want them to keep state and stop repeating themselves;
- you want an LLM's help with incidents, but want it to act only with your approval, or inside narrow limits you set.

It is not a good fit for large fleets, compliance auditing, or when you need long-term metrics and graphs.

## Where to start

- [Quick start](quick-start.md): one machine, about ten minutes.
- [How it works](concepts/how-it-works.md): from a check to a card to an approved action.
- [Security model](security.md): what the model can and cannot do.
