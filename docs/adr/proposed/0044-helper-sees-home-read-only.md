# 0044. The helper sees the home directories, read-only

- Status: Proposed
- Date: 2026-11-28

## Context

[0031](../0031-helper-and-skill-runner-delivery.md) fixes the helper unit's sandbox as a measured baseline, and `cargo xtask arch-check` (rule UNIT-3) requires each directive with its value. One of them is `ProtectHome=yes`. It was chosen because `ProtectSystem=strict` alone leaves `/home`, `/root` and `/run/user/<uid>` writable.

The `disk.read` group (the `disk_usage_top` skill) sizes the directories directly under `/var/log`, `/var/lib/docker` and `/home`. `/var/log` and `/var/lib/docker` are visible to the helper today. `/home` is not: with `ProtectHome=yes` it is an empty, inaccessible directory in the helper's mount namespace, so there is nothing to size.

## Decision (proposed)

Change the helper unit, and only the helper unit, to `ProtectHome=read-only`.

- Under `ProtectSystem=strict` the rest of the system is already read-only, and `read-only` makes the home directories read-only too, so the property that `yes` protected (no writable path outside `ReadWritePaths=`) still holds.
- The helper keeps the same capability set. It reads `/home` with `CAP_DAC_READ_SEARCH`, which is already in its bounding set.
- The skill runner unit and the hub unit keep `ProtectHome=yes`.
- `xtask` rule UNIT-3 gets the helper's value as `read-only`; the runner's list is unchanged.

## What this does not do

The helper answers `disk.read` with directory names and byte counts for the three fixed roots only. It never reads a file's content, never takes a path from the request and never follows a link out of a root.

## Until this is accepted

The read works for `/var/log` and `/var/lib/docker`. For `/home` the helper detects that its own unit hides the directory (a directory with no permission bits) and answers that plainly instead of an empty list.

## Consequences

- If accepted: the unit file, `docs/book/src/reference/helper.md`, `xtask/src/arch/rules.rs`, and the unit tests in `xtask/src/arch/units_tests.rs` change in one commit, and `deploy/test/identities.sh` measures that a write below `/home` still fails from the helper.
- If rejected: `disk_usage_top` on `/home` stays unavailable on a host whose helper runs under the baseline, and the skill's description says so.
