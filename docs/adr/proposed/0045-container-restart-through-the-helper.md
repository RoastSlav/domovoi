# 0045. A person can approve restarting one container, done by the helper

- Status: Proposed
- Date: 2026-11-28

## Context

`container.restart` exists as a contract so a rule can name it and the registry can explain it, but nothing dispatches it. This is pinned on purpose:

- `EXECUTABLE_BUILTINS` is `["unit.restart", "firewall.block_source"]`, and the gate test `container_restart_has_no_dispatch_path` (`crates/domovoi-hub/tests/gates.rs`) asserts that `container.restart` is on neither closed list and that no production source names a Docker write operation.
- The helper's operation list is the bound on what a compromised agent can ask of root (`security.md`). A helper operation that restarts a container widens it, so the owner decides it.
- The registry answers `docker_write_unsupported` whatever the helper reports, and `[docker] write_containers` is accepted and ignored.

The owner wants a fresh install to offer container restarts after a person approves each one. That needs the gate and the closed lists to change, which a code change alone may not do.

## Decision (proposed)

1. **One new helper operation, `container_restart`, in the existing `docker.write` group.** The request carries one `ContainerRef` (name or id, validated by the existing slot) and nothing else. The helper:
   - passes the write tier gate (platform record, `allow_write_groups_on_untested`) like `systemd.write`;
   - finds the container with its own read client and refuses one that does not exist (`target_not_found`);
   - refuses a container named in `[safety] protected_containers`, by name or by id, and, when `[docker] write_containers` is not empty, a container not listed there;
   - draws on the same `[limits] mutations_per_hour` count and state lock as `unit_restart`;
   - runs `docker restart --time 10 -- <name>` through `ProcessExecutor` with an argv vector, an empty environment and a timeout, never `sh -c`, and answers the exit status.
2. **Human only.** `container.restart` is added to `EXECUTABLE_BUILTINS` and stays out of `POLICY_DISPATCHABLE` and `POLICY_ONLY`. The engine builds the plan hash from the host, the container's full id and the name, the dispatch refuses a row that carries a permit, and the agent refuses `authorization_kind = policy`, as it does for package changes. Nothing but an authenticated person's approval starts one (INV-1).
3. **Registry.** `docker_write_unsupported` is replaced by the reasons a helper gives: the group is not enabled, the platform gate, the engine is absent. The row is available when the helper offers `docker.write` and passes the gate.
4. **Installer.** `helper.toml` gets `docker.write` in `groups` when the Docker socket exists, and a plain-words line when it does not.
5. **The gate test is rewritten, not removed.** It keeps asserting that `container.restart` is not policy dispatchable and that no source names `docker_exec`, `docker stop`, kill or remove operations, and it names the one allowed operation, `container_restart`, and the one file that builds its argv.

## Consequences

- If accepted: about twenty files in six crates (core protocol and plan, helper operation and budget, agent request handler, engine plan check and dispatch, hub registry, installer), each with tests, in one change.
- If rejected: `container.restart` stays a named but undispatchable contract and the registry keeps saying so.
- The helper unit's sandbox needs the Docker socket, which root already opens for `docker.read`, and the `docker` command line program, which is a new runtime dependency of the helper on hosts that use Docker.
