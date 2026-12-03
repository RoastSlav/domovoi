# Capabilities

A **capability** is one thing Domovoi can do to a host: read its containers, read its journal, run a skill, look up an incident. Each one is described by a **contract** that the hub itself owns: an id such as `container.logs` or `skill.prune_logs`, a title, the effect class it carries, the kind of target it acts on, and where it executes.

Agents do not define capabilities. An agent reports what it implements — a list of contract ids and versions, plus a summary of every skill it loaded — and the hub decides which contracts exist and how dangerous each one is. Nothing an agent sends can add a capability or change its effect class.

## Where you see them

Open a host (**Hosts**, then the host) and choose its **Skills** tab. It has four parts:

- **Skills**: each skill the agent reports, with its risk, and a switch. Switching a skill off for one host leaves it on the host and in the list, and Domovoi stops running it and stops offering it. The switch only narrows; running a skill still needs approval.
- **Package skills**: the packages installed on that host and their skills switch (see [Packages](../guide/packages.md)). It appears only when the host has packages.
- **What it can do**: every capability, which ones are available, and why each of the others is not.
- **What may run without you**: the host's unattended limits, described below.

## The eight states

Every capability answers one question: *would the hub offer this here, and if not, why not?* The tab lists the available ones first and folds the rest into groups that share a reason; open **Show why N are not available** to see them.

- **Available** — the host implements it, you enable it, and nothing it needs is missing.
- **Not installed** — the host's own list, read completely, does not contain it.
- **Switched off here** — you switched it off for this host; the agent still has it.
- **Not allowed by the host** — the host's own unattended limit does not cover it.
- **Unavailable** — the host has it, but something it needs is missing or broken right now, such as an isolated skill runner or a container runtime.
- **Host not seen yet** — this host has never connected to this hub run.
- **Host offline** — the host had connected and its agent is gone.
- **Agent needs an upgrade** — the host's agent speaks another protocol version than the hub.

## What "available" does not mean

Available is not approved. The tab says the hub would offer the capability on that host; whether a particular request may run is decided when the request is made, by the policy layer and, for anything that changes a host, by you. The capability list only reports: it never enables, disables or approves anything.

## Host limits

Every host decides for itself what may run without a person: the `[unattended]` section of its `agent.toml` is its unattended ceiling. The agent sends a summary of it when it connects, and **What may run without you** on the host's Skills tab shows that summary, read-only. Hub policy may only narrow what the host allows, never widen it.

- A list of capabilities, each with how many times an hour it may run, means the host allows those unattended.
- "Nothing" means the host allows nothing unattended: every action on it waits for a person, and no policy can change that. A host that has not reported limits (it is offline, or its agent does not send them) is treated the same way.
- "The host's limits could not be read" means the host sent something the hub could not read. It is treated as not allowed.

To change a host's limits, edit the `[unattended]` section of `/etc/domovoi/agent.toml` on that host and restart the agent. The hub has no way to do it.

## The host's own list

The hub reads a host's implementation list page by page and checks it against the fingerprint the agent announced. If any part of that read fails — a page does not arrive, the agent leaves, the fingerprint does not match — the list is shown as unverified, and a capability missing from it is never reported as "not installed": an unread list proves nothing about what a host lacks.
