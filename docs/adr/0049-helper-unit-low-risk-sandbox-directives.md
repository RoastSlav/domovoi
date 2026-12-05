# 0049. The helper unit carries the low-risk sandbox directives

- Status: Accepted
- Date: 2026-12-05

## Context

The helper runs as root with `CAP_SYS_ADMIN` and no user namespace. A root process in that position can write `/proc/sys` (for example `kernel.core_pattern`), which is a root escape if code execution is ever gained in the helper. [0036](0036-helper-read-operations.md) fixed the unit's capability set but left several cheap sandbox directives out.

## Decision

The helper unit adds `ProtectKernelTunables=yes`, `ProtectControlGroups=yes`, `LockPersonality=yes`, `RestrictRealtime=yes`, `RestrictSUIDSGID=yes`, `SystemCallArchitectures=native`, `RestrictAddressFamilies=AF_UNIX AF_NETLINK AF_INET AF_INET6`, `ProtectClock=yes` and `ProtectHostname=yes`. `ProtectKernelLogs=no` is written out because the kernel-log read needs `/dev/kmsg`. `UNIT-3` pins each one, and the privileged rows of `deploy/test/identities.sh` run every helper operation under the hardened unit.

No helper operation writes a sysctl or a cgroup: units restart through D-Bus and PID 1 does the cgroup work. The address families cover the unix sockets (Docker, D-Bus), netlink (`ss`, `ip`, `conntrack`, `nft`) and IP for an owner-set Docker endpoint.

## Consequences

- The `/proc/sys` write path is closed. Remounting the `ProtectSystem` mounts read-write is not: that needs a syscall filter, added in [0051](0051-helper-unit-syscall-filter.md) after the capability and syscall set were measured on real SATA and NVMe hardware.
- The capability set is unchanged.
