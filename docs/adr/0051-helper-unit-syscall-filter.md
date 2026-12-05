# 0051. The helper unit filters its system calls

- Status: Accepted
- Date: 2026-12-05

## Context

The helper runs as root with `CAP_SYS_ADMIN`. `ProtectSystem=strict` makes the filesystem read-only through mounts, and a root process holding `CAP_SYS_ADMIN` can remount them read-write, load modules or `kexec`. [0049](0049-helper-unit-low-risk-sandbox-directives.md) closed the `/proc/sys` path and left this one for a syscall filter, which needed a measurement (decision OD-1) of what the read operations really need.

## Measurement

Each helper tool (`smartctl --scan-open`, `smartctl --all`, `dmesg --kernel`, `ss`, `du`, `nft list ruleset`, `nft -c -f -`, `systemctl show` over D-Bus, `docker ps` over the socket) ran in a transient `systemd-run` service with the helper unit's sandbox properties, in four variants: today's capabilities; without `CAP_SYS_ADMIN`; today's capabilities with the filter `@system-service` and `~@mount`; both. Run on 2026-12-05:

| Host | Kernel | systemd | Disks | Without `CAP_SYS_ADMIN` | `@system-service` and `~@mount` |
| --- | --- | --- | --- | --- | --- |
| chuchi (Ubuntu 26.04) | 7.0.0-43 | 259 | NVMe WDC SN730 | NVMe SMART fails | only `dmesg` fails |
| tyron (Ubuntu 24.04) | 6.8.0-149 | 255 | 4 SATA HDD, NVMe XPG GAMMIX S11 Pro | NVMe SMART fails, SATA SMART works (same output on all four disks) | only `dmesg` fails |
| kuker (Debian 13, Raspberry Pi, aarch64) | 6.18.60 | 257 | USB HDD that smartctl does not see | not applicable | only `dmesg` fails |
| Omarchy desktop (Arch) | 7.2.15 | 262 | NVMe ADATA SX8200PNP (no smartctl installed) | not applicable | only `dmesg` fails |

The NVMe failure is `NVME_IOCTL_ADMIN_CMD: Permission denied`. `ss`, `du`, `nft list`, `nft -c` (netlink), `systemctl` (D-Bus), `docker ps` (socket) and smartctl over SAT and NVMe all work under the filter on every host. `mount -o remount,rw /` under the filter is refused. Writes were not measured on the real hosts; the privileged rows of `deploy/test/identities.sh` run the unit restart, the container restart and the nft apply, confirm and rollback under the real unit.

`dmesg` fails under `@system-service` because it reads the ring buffer with `syslog(2)`, which that group leaves out; `/dev/kmsg` is closed by the device policy, so there is no other path.

## Decision

The helper unit adds, in this order:

```
SystemCallFilter=@system-service syslog
SystemCallFilter=~@mount
SystemCallErrorNumber=EPERM
```

systemd unions the allow-list lines and then removes every deny-list line from the result, so `~@mount` takes `mount`, `umount2`, `fsopen`, `fsmount`, `move_mount`, `pivot_root` and the rest of the group out of the allowed set. A refused call returns `EPERM` rather than killing the helper with `SIGSYS`, which gives the caller a normal error. `UNIT-3` pins the two filter lines and the error number, and the capability set stays as it is.

`CAP_SYS_ADMIN` stays: NVMe SMART needs it on every NVMe host measured, and only SATA works without it. The fallback of [0036](0036-helper-read-operations.md), a second NVMe-only unit, is not built: one unit is simpler, and with the filter in place the capability no longer opens the remount escape.

A privileged row, `helper_cannot_remount_root_read_write`, runs `mount -o remount,rw /` under the shipped unit's properties and expects it to be refused.

## Consequences

- The helper cannot remount, mount, `pivot_root` or use the new mount API, so `ProtectSystem=strict` holds against a compromised helper. Module loading and `kexec` are outside `@system-service` already.
- A future helper operation that needs another syscall outside `@system-service` fails with `EPERM`; the privileged rows catch it.
- Re-run the measurement on a real host with `systemd-run` and the unit's properties before changing the filter.
