<p align="center">
  <img src="docs/assets/domovoi.svg" width="96" height="96" alt="">
</p>

<h1 align="center">Domovoi</h1>

<p align="center">
  <strong>A self-hosted overseer for your servers.</strong><br>
  It watches your hosts, works out what went wrong, tells you in plain language,<br>
  and changes nothing until you say yes.
</p>

<p align="center">
  <a href="https://github.com/RoastSlav/domovoi/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/RoastSlav/domovoi/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://RoastSlav.github.io/domovoi"><img alt="Docs" src="https://img.shields.io/badge/docs-book-blue"></a>
  <a href="https://github.com/RoastSlav/domovoi/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/RoastSlav/domovoi?include_prereleases&label=release"></a>
  <a href="#license"><img alt="License: PolyForm Noncommercial 1.0.0" src="https://img.shields.io/badge/license-PolyForm%20Noncommercial--1.0.0-orange"></a>
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="https://RoastSlav.github.io/domovoi">Documentation</a> ·
  <a href="docs/book/src/security.md">Security model</a> ·
  <a href="examples/skills">Starter skills</a>
</p>

<p align="center">
  <img alt="Domovoi's Home page: three things need you, a plan waiting for approval, two critical incidents, each host's state, and what happened since your last visit." src="docs/assets/screens/home.webp">
</p>

Named after the Slavic household spirit that quietly keeps a home in order.

> **Beta, v0.1.x.** Domovoi is tested, but it is new and has had little time on real servers. Expect rough edges, try it first on machines where a mistake is cheap, and keep backups. No platform is release-tested yet, privileged helper writes need a per-host opt-in (`allow_write_groups_on_untested`), there is one admin account (allowlisted Discord users act as it), the hub and agent must share the same protocol `major.minor`, and CI's real-systemd coverage is one Ubuntu 24.04 x86_64 runner. See the [security model](docs/book/src/security.md).

## The problem

It is 3 a.m. and your phone says "disk almost full". It does not say which disk, what filled it, or whether it is safe to clean. You keep a few cron scripts and five dashboards, none of them maintained, and you would never let a chatbot loose on the box, because one wrong `rm -rf` ends the evening.

Domovoi sits in the middle. It watches, groups the noise into one incident per problem (per host and target), asks a language model of your choice, hosted or local, to read the evidence, and tells you what happened, the likely cause and one next step. If a fix is possible, it shows you the exact plan. **By default, nothing runs until you approve it.**

## A bad night, with Domovoi

### 1. Something breaks, and you get one incident with an explanation

`/var` on your NAS crosses 90%. Instead of fifty alerts you get one incident. The investigation has already worked out what grew and why, and what to do next, including the step you should take by hand so it does not happen again.

<img alt="An incident page: /var is 92% full. What happened: /var is filling up with archived journal files, with the evidence, the likely cause, the next step and a step to do by hand." src="docs/assets/screens/incident.webp">

### 2. You see the exact plan, and by default nothing runs until you approve it

The fix is a plan bound to a hash: this skill, this host, these arguments. Change any of them and it is a new plan that needs a new yes. A step that deletes anything is marked destructive and needs its name typed before it runs, so it can never be one stray tap.

<img alt="An operation waiting for approval: the destructive skill Vacuum journal on nas, keep 14 days, with its plan hash, and a box to type the skill's name before Approve." src="docs/assets/screens/approval.webp">

### 3. It checks its own work

After an approved fix runs, Domovoi runs the original check again. If it passes, the incident resolves itself. If the result of a run was lost, it is shown as unknown and never retried for you.

The same cards arrive in Discord, with buttons to acknowledge, mute, approve or deny, and a thread for follow-up questions. A destructive step has no chat button: it is approved in the web UI only.

## Ask about your hosts

The **Operator** is a read-only chat for "what is using the disk on `nas`?" It answers from what Domovoi already knows, reads a host when you point it at one, and keeps the conversation across restarts.

<img alt="The Operator answering 'How is nas doing?' with disk, memory, containers and temperatures, and the quickest fix." src="docs/assets/screens/operator.webp">

**Ctrl K** searches hosts, incidents, operations, notes, facts, chats, packages and rules from any page, or turns what you typed into a question.

<img alt="The Ctrl K palette searching 'var' and finding the incident, its operation, and an option to ask the Operator." src="docs/assets/screens/search.webp">

## What it does for you

- **Watches your hosts and the alerts you already have.** Built-in checks cover containers, systemd units, disks, memory, temperatures, SMART, kernel errors, SSH logins and power. Alertmanager, Uptime Kuma and any signed webhook feed the same pipeline.
- **One incident per problem, not fifty alerts.** Repeats fold into the incident. You get reminders instead of spam, quiet hours, and a daily digest that collapses healthy hosts into one line.
- **Investigates with read-only tools.** The model reads logs, container state and earlier incidents on the host. It cannot change anything, and it treats log lines and alert text as untrusted data.
- **Runs your own scripts as safe "skills".** A skill is a folder with a manifest: a declared risk, validated parameters and a check to run afterwards. There are [eleven starter skills](examples/skills) (eight on a three-identities host), and signed packages bring more.
- **Lets you try automation before it acts.** A policy of rules can run in watch-only mode first, recording what it would have decided. Only restarting a service and blocking a network source can ever run without you, inside limits you set on each host.
- **Remembers.** Finished investigations become short summaries you can search, so a repeat problem starts with what fixed it last time. You can also record facts about your hosts for the model to use.
- **Keeps what you tell it to keep.** Retention is set per kind of data, and the audit log of who approved what is hash-chained so tampering shows.

## How it keeps you safe

Each of these is enforced in code and covered by a test or by the architecture checker. The [security model](docs/book/src/security.md) lists them with their tests.

<img alt="The Audit page: every action, sign-in and decision in order, with a strip saying the newest entries chain back unchanged." src="docs/assets/screens/audit.webp">

- **Only a person approves.** The model's tools are a closed set with no approve tool, and nothing in a log, alert or chat message counts as an approval.
- **You approve exactly what runs.** An approval is bound to the plan by a hash. If the skill, the arguments, the host or its key change, the run is refused.
- **The model reads, it does not act.** It has read-only tools, bounded budgets and redacted input.
- **No shell, ever.** Fixes run as argument lists with validated parameters, and the agent re-checks them on the host right before they run.
- **Skills are sandboxed.** On a standard install they run as their own unprivileged account, apart from the agent and from the small root helper that does the few privileged reads.
- **Packages are signed.** The agent verifies them against keys the hub cannot change, a person approves each install with a password, and installing one never enables or runs it.
- **Destructive means typed.** A destructive step needs its name typed in the web UI and has no chat button.
- **Unattended action is off by default.** It needs a published policy rule on the hub and an `[unattended]` opt-in in the agent's config on the host, and only a service restart or a network block can ever run that way. Shadow recording of what a rule would do is a separate, optional setting.
- **Agents dial out over TLS.** A guarded host needs no open port, and a revoked key can never reconnect.
- **Secrets stay secret.** They are never logged, shown in the API or put into prompts.
- **The audit log is tamper-evident.** Every row is hash-chained, and `domovoi audit verify` checks it.
- **Limits on every side.** Rate limits, a ceiling set on each host, sessions with CSRF tokens, a strict CSP, and your password again for risky settings.
- **It is tested.** Gate tests protect each invariant, an architecture checker forbids new paths around them, and scored drills (prompt injection, decoys, fixes that are only destructive) run on every change.

Domovoi does not protect you from a compromised root account on a host, from you approving something you did not read, or from a hub whose own machine is taken over in full. See [what is not protected](docs/book/src/security.md#what-is-not-protected).

## Quick start

On a Linux machine (x86-64 or 64-bit ARM), download the installer, read it, then run it as the hub. The installer starts the hub and prints the setup link:

```sh
curl -fsSLO https://github.com/RoastSlav/domovoi/releases/latest/download/install.sh
less install.sh
sudo sh install.sh --role hub
```

No config file is needed. Open the setup link to create your account, connect a model in **Settings**, and enroll your first host with **Add host**. Discord is optional: everything also works from the web UI, and chat adds buttons and threads. The [quick start](docs/book/src/quick-start.md) goes from there to a first triaged incident in about ten minutes.

`--role hub` installs the hub only, which is what we recommend on its own machine. `--role both` also runs an agent on that machine, as root. Other hosts get `--role agent`. See [what can change a host](#what-can-change-a-host) before you pick.

To check a release before you run it (the archive and `install.sh` both carry a signed attestation, and the installer can pin an archive hash), follow [Verify the download](docs/book/src/install/binary.md#verify-the-download). Piping the script into `sudo sh` still works, but you then run it unread.

For Docker, see [`deploy/compose`](deploy/compose). For the agent in a container, for example on a NAS, see the [container agent guide](docs/book/src/install/container-agent.md).

## What can change a host

It depends on how the agent runs on that host. Whatever the layout, a person approves each change, apart from the two unattended capabilities described above.

| Layout | What can change the host |
|---|---|
| Root agent (`--role both`, older installs) | All skills, after approval. There is no privilege boundary, and no unattended execution. |
| Three identities (the default for `--role agent` on systemd) | Read skills only, and only when the platform tier allows it. Through the root helper: `unit.restart`, `container.restart` (for containers you list) and `firewall.block_source`, each switched on per host in `helper.toml`. |
| Container agent | Watching only. It refuses every skill. |

The [skills guide](docs/book/src/guide/skills.md#what-a-skill-can-reach) has the detail.

## Plug in what you already have

Uptime Kuma, Alertmanager or your own scripts feed the same incidents. One webhook block is all the setup:

```toml
[webhooks.kuma]
kind = "uptime_kuma"
auth = "bearer"
secret = { env = "DOMOVOI_KUMA_TOKEN" }
default_host = "nas"
```

<details>
<summary><strong>A skill is just as small.</strong> Here is the whole manifest of the starter skill that restarts a container.</summary>

```toml
name = "restart_container"
description = "Restart one Docker container, then re-run the check that raised the incident."
risk = "write"
entry = "run"
timeout = "2m"
applies_to = ["container.expected_down", "container.unhealthy", "container.restart_loop"]
max_output_bytes = 8192

[[params]]
name = "container"
description = "The container's name"
kind = { type = "string", pattern = '^[A-Za-z0-9][A-Za-z0-9_.-]{0,127}$', max_len = 128 }

[verify]
recheck = true
delay = "30s"
```

When a container keeps crash-looping, the investigation can propose this skill with `container=plex`. You approve, the hub checks that the plan is unchanged, the agent re-checks it against its own copy of the skill and runs it, and 30 seconds later the original check runs again.

</details>

## How it works

One binary, two roles. The **agent** runs on each host you guard: it runs the checks, reads what the hub asks for and runs approved skills. The **hub** holds everything shared: the web UI and API, the incident manager, the operation service, chat, the model calls and the SQLite database. Agents dial out to the hub, so a guarded host needs no open port.

```mermaid
flowchart LR
  subgraph host["Each guarded host"]
    A[agent] --> C[checks and skills]
  end
  A -- "TLS, agent dials out" --> H
  K[Alertmanager, Uptime Kuma] -- "signed webhooks" --> H
  subgraph hub["Hub"]
    H[API and web UI] --> I[incident manager]
    I --> O[operation service]
    I --> DB[(SQLite)]
    O --> DB
  end
  O <--> L[LLM]
  H <--> D[Discord]
  U[You] <--> D
  U <--> H
```

<details>
<summary><strong>Incidents, operations and steps</strong></summary>

An **incident** is one problem on one host, however many alerts it raises:

```mermaid
stateDiagram-v2
  [*] --> Pending: first signal
  [*] --> Open: urgent signal
  Pending --> Open: confirmed
  Pending --> [*]: cleared first
  Open --> Acked: you acknowledge
  Open --> Muted: you mute
  Acked --> Muted
  Muted --> Open: mute ends
  Open --> Resolved: signals clear
  Acked --> Resolved
  Muted --> Resolved
  Resolved --> Open: fires again soon
```

Each new incident starts an **operation**: a durable piece of work made of **steps**. A step is one immutable record (a model turn, a read from the host, a plan, a question to you, an approval, a run, a check afterwards). Steps are never edited, so the history reads in order and survives a restart.

```mermaid
flowchart LR
  B[build context] --> M[ask the model]
  M --> E[read evidence]
  E --> M
  M --> Q[question to you]
  Q --> M
  M --> P[plan]
  P --> AP{approval}
  AP -- approved --> X[execution]
  AP -- denied or expired --> N
  X --> V[verification]
  V --> N[notify]
  M --> N
  N --> Z[close]
```

An operation is queued, running, waiting for an approval, an answer, an agent or a timer, paused, or finished (succeeded, failed, escalated or cancelled). A budget that runs out pauses it. An **execution** that may have run but whose result was lost is shown as unknown and is never retried for you.

- **Agent:** runs checks on a schedule, serves the hub's read requests, runs approved skills and keeps signals on disk while the hub is away.
- **Hub:** correlates signals into incidents, runs investigations, delivers cards and holds the audit log.
- **Effect:** work that must happen later (a re-check, a card) is stored in the same commit as the change that asked for it, so a restart loses nothing.
- **Skill:** a script plus a manifest, run directly (never through a shell) as a separate unprivileged account in a sandbox.
- **Policy:** the rules that say what, if anything, may run without you.

</details>

## Documentation

- **User docs:** <https://RoastSlav.github.io/domovoi> (sources in [`docs/book`](docs/book)), starting with the [quick start](docs/book/src/quick-start.md) and the [security model](docs/book/src/security.md)
- **Architecture:** [ARCHITECTURE.md](ARCHITECTURE.md) and the decision records in [`docs/adr`](docs/adr)

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first; it explains the architecture rules CI enforces. [TESTING.md](TESTING.md) shows how to run the checks and the app locally. Please report security issues privately as described in [SECURITY.md](SECURITY.md).

## License

Domovoi is licensed under the [PolyForm Noncommercial License 1.0.0](LICENSE). Personal use is free: at home, in a homelab, for study, hobby projects and research, and by charities, schools, public research bodies, public safety and health bodies and government institutions.

### Who needs a commercial license

As an additional permission under the license, commercial use is free while **you and your company together earned less than €100,000 in the last twelve months**. There is no limit on hosts, users or monitored servers, and nothing in Domovoi counts or reports them.

A commercial license is needed when any of these is true:

- You and your company together earned €100,000 or more in the last twelve months.
- You offer Domovoi, or a product built on it, to other organisations as a hosted or managed service. This is the only case with no size limit, because that is reselling Domovoi itself.
- You need a signed license for a procurement, security or compliance review, at any size.

Crossing the threshold is not retroactive: a business that crosses it mid-year stays covered until the end of that calendar year, and everything done under the threshold stays licensed. Nor is there a trial, a phone-home check or an audit clause; the license is the whole mechanism.

Commercial licenses and questions about which side of the line you are on: <raikov0411@gmail.com>.

Contributions are accepted under the [contributor license agreement](docs/CLA.md), so that the maintainer can offer those commercial licenses.
