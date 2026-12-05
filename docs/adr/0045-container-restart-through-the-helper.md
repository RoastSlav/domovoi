# 0045. A person can approve restarting one container, done by the helper

- Status: Accepted
- Date: 2026-11-28

## Context

The helper's operation list is the bound on what a compromised agent can ask of root (`security.md`). A helper operation that restarts a container widens it, so it is decided here and pinned by a gate test. `container.restart` was a contract only a rule could name; nothing dispatched it. A fresh install should offer container restarts after a person approves each one.

## Decision

1. **One helper operation, `container_restart`, in the `docker.write` group.** The request carries one container (the full id the approval bound) and nothing else. The helper:
   - passes the write tier gate (platform record, `allow_write_groups_on_untested`) like `systemd.write`;
   - finds the container with its own read client and refuses one that does not exist (`target_not_found`);
   - refuses a container named in `[safety] protected_containers`, by name or by id, and, when `[docker] write_containers` is not empty, a container not listed there (`target_protected`, `target_not_allowlisted`);
   - draws on the same `[limits] mutations_per_hour` count and state lock as `unit_restart`;
   - runs `docker --host unix://<socket> restart --time 10 -- <full id>` through `ProcessExecutor` with an argv vector, an empty environment and a timeout, never `sh -c`, and checks the container's own `StartedAt` afterwards.
2. **Human only.** `container.restart` is in `EXECUTABLE_BUILTINS` and in `HUMAN_ONLY`, and stays out of `POLICY_DISPATCHABLE` and `POLICY_ONLY`. The plan hash binds the host, its enrolled key, the container's full id and the execution. The engine refuses a row that carries a permit, and the agent refuses `authorization_kind = policy`. Nothing but an authenticated person's approval starts one (INV-1).
3. **Registry.** The row is available when the helper offers `docker.write` and passes the gate. Otherwise it says `helper_docker_group_missing` in plain words (Docker may be absent, or the group, the platform record or the opt-in is missing).
4. **Installer.** A new `helper.toml` gets `docker.write` in `groups` when a Docker socket exists, and a plain-words line when it does not.
5. **The gate test names the one allowed path.** `container_restart_has_exactly_the_allowed_dispatch_path` fails when any file outside the listed ones names the operation, or any source names a stop, kill, remove, exec or create.

## Consequences

- The helper gains one command, `docker restart`, run as root on a person's approval. A compromised agent can ask for it with a full container id, but only for a container the owner has not protected and within the hourly write count.
- The helper's runtime depends on the `docker` command line program on hosts that use Docker.
- Rejecting this later means removing the request variant, the group's operation and the list entries together; the gate test then goes back to asserting the contract is on neither list.

## Amendment (2026-12-05)

An empty `[docker] write_containers` now allows no container, as an empty `[systemd] restart_units` allows no unit. Decision 1 above no longer applies to an empty list. A compromised agent can reach anything the helper allows, so the helper's defaults must be tight (ADR 0030 §5). To upgrade, list your containers in `[docker] write_containers`.
