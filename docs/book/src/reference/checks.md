# Built-in checks

Every agent check runs on its own cadence. A run reports one observation per target. An observation is either *firing* (the condition holds) or *ok* (the target is fine, so an open incident for it can resolve). Volatile values such as counts and measurements are evidence; they are never part of a target, so they never split one problem into several incidents.

On a [container agent](../install/container-agent.md#what-a-container-agent-can-and-cannot-do), the journal and systemd checks are unavailable; disk, memory, process and Docker checks work.

Checks read host files only through the agent's host filesystem (rooted at `/`, or `/host` in container mode). They run commands only through the fixed templates listed at the end of this page. The programs are looked up in the agent's own filesystem, where they run, not under `/host`. In container mode the journal and systemd checks are unavailable (see [Container-mode agent](../install/container-agent.md)). A run that takes longer than 20 seconds is abandoned.

Thresholds are set per check in `agent.toml`:

```toml
[checks."disk.free"]
interval = "5m"
thresholds = { warning_free_pct = 10, critical_free_pct = 4 }
```

An unknown threshold key is an error that names the key. Every check is enabled unless its section sets `enabled = false`.

Overrides saved in the hub (`PUT /api/v1/hosts/{name}/checks`) follow the same rules, and the hub refuses a bad one with a 400 that names the key and the allowed range: an unknown check, an unknown threshold key, a value outside its range (percentages 0 to 100, counts 1 to 1000 and so on), and an interval below the minimum for that check (60 seconds for `disk.free`, `system.reboot`, `system.reboot_required` and `security.fail2ban`, 300 for `smart.health`, 10 for the others, and at most 86400). The agent checks every override again when it receives it; it applies none of a refused check's override and tells the hub why, and the hub shows the reason as `refused` on the host's checks.

When the hub's own Docker setting for a host is switched off, the container capabilities (`container.list` and the ones that target a container) show as unavailable with the reason "Docker is not in use on this host", which names the setting. One limit of the "available" label on a host's checks: an agent older than this build shows `disk.smart_report` as available although it does not run that check until the agent is upgraded.

## Summary

| Key | Source | Default cadence | Class | Fires when (defaults) |
| --- | --- | --- | --- | --- |
| `disk.free` | `/proc/self/mounts`, `statvfs` | 5m | normal | free space below 15 % (warning) or 6 % (critical) |
| `memory.available` | `/proc/meminfo` | 1m | normal | available memory below 1.5 GiB; swap more than 50 % used |
| `temperature.cpu` | `/sys/class/hwmon`, `/sys/class/thermal` | 1m | normal | hottest CPU sensor at or above 88 °C (warning) or 95 °C (critical) |
| `system.reboot` | `/proc/sys/kernel/random/boot_id` | 1m | immediate | the boot id changed since the last run |
| `system.reboot_required` | `/var/run/reboot-required` | 1h | normal | the file exists |
| `kernel.errors` | kernel journal | 1m | immediate | a known error pattern appears |
| `power.supply` | `/sys/class/power_supply` | 30s | normal, immediate on battery | running on battery; low battery; charge limit not applied |
| `container.expected_down` | Docker | 1m | normal | a learned container is missing or not running |
| `container.unhealthy` | Docker | 1m | normal | a container's health check fails |
| `container.restart_loop` | Docker | 1m | normal | 3 or more restarts within an hour |
| `container.new` | Docker | 1m | immediate | a new container outside any stack appears |
| `unit.failed` | `systemctl` | 1m | normal | a unit is in the failed state |
| `unit.watch` | `systemctl` | 1m | normal | a listed unit is not active; 3 or more restarts within an hour |
| `smart.health` | `smartctl` | 1h | normal | a SMART counter grew; NVMe critical warning, wear or heat |
| `security.ssh_login` | sshd journal | 1m | immediate | any SSH login (warning from the internet, info from the LAN) |
| `security.sudo_failure` | sudo journal | 1m | immediate | failed sudo authentication |
| `security.fail2ban` | `fail2ban-client` | 5m | normal | 20 or more bans within an hour (info) |
| `security.new_port` | `/proc/1/net/*` | 1m | immediate | a new non-loopback listener appears |
| `security.listener_gone` | `/proc/1/net/*` | 1m | immediate | a listener the agent saw is gone for two runs in a row |

Network probes (`probe.tcp`, `probe.http`, `probe.gateway`) are described at the end of this page.

## `disk.free`

Free space on every real filesystem. The check skips pseudo filesystems and read-only images: `autofs`, `binfmt_misc`, `bpf`, `cgroup*`, `configfs`, `debugfs`, `devpts`, `devtmpfs`, `efivarfs`, `fusectl`, `hugetlbfs`, `mqueue`, `nsfs`, `overlay`, `proc`, `pstore`, `ramfs`, `rpc_pipefs`, `securityfs`, `squashfs`, `sysfs`, `tmpfs` and `tracefs`. A mount made read-only (`ro` in its mount options: an ISO image, a loop mount, a snap, an immutable bind mount) is skipped too, because nothing can be written or freed there. The exception is `/usr`, `/etc`, `/boot`, `/boot/efi`, `/efi` and `/home`: the agent's service sandbox makes those read-only on an ordinary disk, so they are still checked. A filesystem is reported once, however many times it is mounted: bind mounts of the same device (the agent's own sandbox mounts `/etc`, `/usr` and others from the root disk) collapse into the one with the fewest path components, so the target of the root disk is `/`, not `/etc`. Targets that were named after a bind mount resolve on the next run. A network or virtual filesystem (`9p`, `virtiofs`, `drvfs`, `nfs`, `nfs4`, `cifs`, `smb3`, `smbfs`, `fuse*`) that reports exactly the same size and free space as one already reported is the same filesystem mounted again (WSL mounts the Windows drive in several places) and is reported once.

Two more findings come from the same check. A real disk (ext4, xfs, btrfs, vfat, ...) that is mounted read-only although `/etc/fstab` lists it read-write, or although the same device is mounted read-write elsewhere, raises a warning `<mount> is mounted read-only but should be writable` on the target `ro:<mount>` (the kernel does this after disk errors). Mounts that are read-only by design (loop, ISO, squashfs, snaps, an fstab entry with `ro`, the agent's sandbox paths) stay quiet. A mount whose usage cannot be read, or that reports a size of 0 bytes, raises a warning `usage of <mount> cannot be read`: a hung mount is a finding, not a skipped line.

| Setting | Default | Meaning |
| --- | --- | --- |
| `warning_free_pct` | 15 | Warning below this share of free space |
| `critical_free_pct` | 6 | Critical below this share |
| `floor_free_gib` | 0 (off) | Opt-in: a filesystem with at least this much free space does not warn, whatever its percentage (a 2 TB disk at 9% free has 180 GiB left). It never hides a critical: a disk under `critical_free_pct` always fires |
| `mounts.<mount point>` | none | Per-mount `warning_free_pct`, `critical_free_pct` and `floor_free_gib` |
| `ignore` | `[]` | Mount points to skip |

- **Target:** the mount point, such as `/srv`.
- **Evidence:** `free_pct`, `free_gib`, `total_gib`, `fstype`, `device`.
- **Facts:** `disk.<mount point>.free_gib` (GiB).

## `memory.available`

| Setting | Default | Meaning |
| --- | --- | --- |
| `warning_available_gib` | 1.5 | Warning when `MemAvailable` is below this |
| `critical_available_gib` | none | Critical when `MemAvailable` is below this |
| `warning_swap_used_pct` | 50 | Warning when more than this share of swap is used |

- **Targets:** `available`; `swap` on hosts that have swap.
- **Evidence:** `available_gib`, `total_gib`; for `swap`, `swap_used_pct` and `swap_total_gib`.
- **Facts:** `memory.available_gib` (GiB).

## `temperature.cpu`

The hottest CPU sensor. The check reads hwmon devices whose driver is `coretemp`, `k10temp`, `zenpower`, `cpu_thermal`, `cpu-thermal`, `soc_thermal` or `x86_pkg_temp`, and uses the `temp*_label` of each sensor. Without any of those, it falls back to thermal zones: CPU zones first (`x86_pkg_temp`, `cpu-thermal`, `cpu_thermal`, `soc_thermal`, `acpitz`), otherwise every zone. Readings outside -50 to 200 °C are ignored as broken sensors. A host with no sensors reports nothing.

| Setting | Default | Meaning |
| --- | --- | --- |
| `warning_c` | 88 | Warning at or above this temperature |
| `critical_c` | 95 | Critical at or above this temperature |

- **Target:** none (the whole host).
- **Evidence:** `max_c`, `sensor` (driver and label), `sensors` (how many were read).
- **Facts:** `temperature.cpu.max_c` (°C).

## Event checks and state checks

A **state** check describes how things are now: a full disk, a failed unit. When a later run no longer reports the target, the agent sends a `resolved` signal and the incident closes by itself. An **event** check reports something that happened: a quiet run proves nothing about it. Seven checks are events: `system.reboot`, `kernel.errors`, `container.new`, `security.ssh_login`, `security.sudo_failure`, `security.new_port` and `security.listener_gone`. The agent never sends a recovery for them, so their incidents stay open until a person acknowledges, dismisses or resolves them. (The exceptions are the "cannot read the journal" warning below, which is about the check and not about an event, and a gone listener that comes back.) Acknowledging keeps the incident open; dismissing or resolving closes it. The incident counts further events of the same target (a second login by the same user) instead of opening another card.

## `system.reboot`

Reports a reboot once, with info severity, when the kernel's boot id differs from the one recorded on the previous run. The first run only records the boot id. The observation is immediate, so it is not held back for confirmation runs.

- **Target:** none.
- **Evidence:** `uptime_s`, `boot_id`, `previous_boot_id`.
- **Facts:** `system.uptime_days` (days), on every run.

## `system.reboot_required`

Fires with warning severity while `/var/run/reboot-required` exists, as written by Debian and Ubuntu after updates. It resolves once the file is gone.

- **Target:** none.
- **Evidence:** `packages` (the first 10 from `/var/run/reboot-required.pkgs`, comma-separated) and `package_count`.

## When the journal cannot be read

`kernel.errors`, `security.ssh_login` and `security.sudo_failure` read the journal. An account that may not read the system journal gets an empty answer and a warning from `journalctl`, which is not the same as a quiet host. When journalctl refuses the account, finds no journal, does not finish or fails, the check fails and the agent raises a warning incident for it with the target `journal:unreadable`: "`<check>` cannot read the journal, so its events are not being seen". The evidence field `reason` says why. The cursor stays where it was, so the missed lines are read once access is back, and the warning then resolves by itself. For a refused account, add `domovoi-agent` to the `systemd-journal` group and restart the agent. In a container, where `journalctl` is not used at all, these checks are unavailable and raise nothing.

Such an incident is about the check, not about the host. Its page and its chat card give the reason and the fix, and no triage runs for it, by itself or on request, because a model can read nothing the check could not. Questions in the incident's chat still work.

## `kernel.errors`

Reads the kernel journal since the last run, using a journal cursor kept in the check's state, so every line is looked at once. The first run reads the last 15 minutes. Lines are matched case-insensitively, and each pattern is its own target:

| Target | Matches | Severity |
| --- | --- | --- |
| `io_error` | `I/O error` | warning |
| `oom_kill` | `Out of memory: Killed process` or `oom-kill:` | warning |
| `nvme_reset` | `nvme` followed by `reset` or `timeout` | critical |
| `pcie_uncorrected` | `PCIe Bus Error` followed by `severity=Uncorrected` | critical |
| `pcie_corrected` | `PCIe Bus Error` followed by `severity=Corrected` | info |

- **Evidence:** `count`, `examples` (at most 5 lines, already redacted); `device` for `io_error`, `process` for `oom_kill`.
- Only patterns seen in the current run are reported.
- Journal output is capped at 2 MiB. If the cap cuts off the cursor, the next run starts again from the last 15 minutes.

## `power.supply`

Laptops and hosts with a UPS battery exposed in `/sys/class/power_supply`. A host without a battery (most desktops and servers) reports nothing.

| Setting | Default | Meaning |
| --- | --- | --- |
| `low_battery_pct` | 30 | Critical when a discharging battery is below this charge |
| `charge_limit_pct` | none | The charge limit the battery should apply (`charge_control_end_threshold`) |

| Target | Fires when | Severity |
| --- | --- | --- |
| `ac` | No mains supply is online and a battery is discharging | critical, immediate |
| `<battery>` (such as `BAT0`) | Discharging below `low_battery_pct` | critical |
| `<battery>.charge_limit` | `charge_limit_pct` is set and the battery applies a different limit | warning |

- **Evidence:** `capacity_pct`, `status` and `health_pct` (full capacity over design capacity); `charge_limit_pct` and `applied_pct` for the charge limit.
- **Facts:** `power.<battery>.capacity_pct` and `power.<battery>.health_pct` (%).

## Containers

The four container checks run when a container engine is in use on the host. With the default `[docker] enabled = "auto"`, the agent looks for one every time it starts: Docker, rootless Docker, Podman or rootless Podman, on their usual sockets. Set `[docker] endpoint` for another engine that answers the Docker Engine API, or a `tcp://` socket proxy. The host page in the web UI shows what was found and lets you switch it on or off; `enabled = true` or `false` in `agent.toml` fixes it and the UI can no longer change it. See [Docker and Podman](../guide/containers.md). Containers listed in `[containers] ignore` are skipped by all of them. Targets are container names.

A container is *managed* when it carries the `com.docker.compose.project` label, which compose and Portainer stacks set. Only managed containers without auto-remove are learned, so a throwaway `docker run --rm` never becomes expected.

### `container.expected_down`

A managed container seen running in two consecutive runs becomes expected. From then on, the check reports it every run: fine while it runs, firing while it is stopped or gone. An expected container gone for `[containers] baseline_expiry` (default 7 days) leaves the baseline.

- **Severity:** critical for names in `[containers] critical`, warning otherwise.
- **Evidence:** `state` (`missing` when the container is gone), `image`, `last_seen`.
- **Facts:**
  - `containers.expected_running`, such as "24/24 expected containers running".
  - `container.<name>.image_age_days` (days).
  - `baseline.expired` (the name of a container dropped from the baseline), for an advisory.
- Each run also keeps the last 24 hours of container events (at most 500) for the Docker events read tool and for triage.

The agent's Docker read tools use the same source. `docker_inspect` lists environment variable names only, and `docker_logs` returns at most 256 KiB.

### `container.unhealthy`

Fires with warning severity while a container's health check reports `unhealthy`. Containers without a health check report nothing.

- **Evidence:** `image`, `state`.

### `container.restart_loop`

Fires with warning severity when Docker's restart count grew by at least `restarts` within the last hour. A recreated container (the count drops) counts from zero.

| Setting | Default | Meaning |
| --- | --- | --- |
| `restarts` | 3 | Restarts within an hour that count as a loop |

- **Evidence:** `restarts` (growth in the hour), `window`, `restart_count`.

### `container.new`

Reports once, with info severity, each new container that is not managed and not auto-removed. The first run records the containers already there without reporting them.

- **Evidence:** `image`, `state`.

## `unit.failed`

One observation per failed systemd unit, with warning severity. The check reads `systemctl list-units --state=failed` as JSON where systemd supports it (version 246 and later) and as plain text otherwise. A unit that recovers resolves.

- **Target:** the unit, such as `backup.service`.
- **Evidence:** `load`, `active`, `sub`, `description`.

## `unit.watch`

Units you list must stay active.

| Setting | Default | Meaning |
| --- | --- | --- |
| `units` | `[]` | The units to watch (at most 64) |
| `critical` | `[]` | Units whose failure is critical |
| `restarts` | 3 | `NRestarts` growth within an hour that counts as a restart loop |

`criticality = "critical"` on the check makes every watched unit critical.

| Target | Fires when | Severity |
| --- | --- | --- |
| `<unit>` | `ActiveState` is not `active` | warning, or critical |
| `<unit>:restarts` | `NRestarts` grew by `restarts` within an hour | warning |

- **Evidence:** `active`, `sub`, `result`; `restarts` and `window` for restart loops.

## `smart.health`

Runs `smartctl --scan-open`, then `smartctl --all` per device, both as JSON. A disk in standby is not woken. While a disk that is still listed answers nothing (standby, or unreadable for a moment), the check repeats its last health and temperature with the time they were read, so a sleeping disk is not shown as "No longer reported". Only a disk gone from the scan drops its readings.

Counters fire on an **increase** over the value recorded in the check's state, never on a non-zero value alone:

- The first time a counter is seen, its value is recorded without firing.
- A counter that drops (a replaced disk) is recorded again silently.
- A counter keeps firing until the increase is acknowledged.

| Target | Counter | Severity on increase |
| --- | --- | --- |
| `<device>:reallocated_sector_ct` | ATA 5 | warning |
| `<device>:reported_uncorrect` | ATA 187 | warning |
| `<device>:current_pending_sector` | ATA 197 | critical |
| `<device>:offline_uncorrectable` | ATA 198 | critical |
| `<device>:udma_crc_error_count` | ATA 199 | warning, with a hint to check the cable |
| `<device>:media_errors` | NVMe media errors | critical |

The device itself (target `/dev/sda`, `/dev/nvme0`) fires when:

- The drive's overall assessment fails, or the NVMe critical warning is not zero: critical.
- NVMe `percentage_used` is 90 or more, or the NVMe temperature is 70 °C or more: warning.

Also:

- **Evidence:** `value`, `previous`, `delta` (and `hint`) for counters; `model`, `serial`, `power_on_hours`, `temperature_c` on every observation.
- **Facts:** `smart.<disk>.health` (`PASSED` or `FAILED`), `smart.<disk>.temperature_c` (°C), `smart.<disk>.kind` (NVMe or SATA), `smart.<disk>.model` and `smart.<disk>.power_on_hours` (h).

## `security.ssh_login`

Reads the `ssh.service` and `sshd.service` journal since the last run (with a cursor, like `kernel.errors`) and reports every `Accepted <method> for <user> from <ip> port <port>` line, one observation per user.

- **Severity:** warning when any login in the run came from the internet; info when all came from the local network.
- The local network covers RFC 1918, loopback, link-local, CGNAT (100.64.0.0/10) and unique-local IPv6 (fc00::/7). IPv4-mapped IPv6 addresses are judged as IPv4.
- **Target:** the user.
- **Evidence:** `ip`, `method`, `port`, `network` (`lan` or `wan`) of the latest internet login, else of the latest login; `count`.
- **Expected logins:** a login you expect is a [known condition](../concepts/incidents.md#known-conditions) on `security.ssh_login`: the target is the user, and the conditions can test the evidence. A matching login is stored as history and never alerts. The conditions are `network` equals `lan` for the local network, and `ip` with `in_network`, whose value is one address, such as `192.168.1.20`, or a range in CIDR form, such as `192.168.1.0/24`. A condition with a malformed range matches nothing, and an address never matches a range of the other family. An IPv4-mapped IPv6 address is compared as the IPv4 address it maps, so it matches IPv4 ranges, the way the `network` classification judges it. The web UI does not have a page for these rules: make one with **Dismiss as expected** on a login incident, or with `POST /api/v1/ack-rules`.
- **First scan:** logins that already happened before the agent arrived are history. They are never muted or marked known by themselves.

## `security.sudo_failure`

Reads journal messages with the `sudo` syslog identifier since the last run and fires with warning severity for `authentication failure` and `incorrect password attempts`.

- **Target:** the user.
- **Evidence:** `count`, `example`.

## `security.fail2ban`

Optional: the check reads nothing until you list jails.

| Setting | Default | Meaning |
| --- | --- | --- |
| `jails` | `[]` | The jails to read |
| `bans_per_hour` | 20 | Bans within an hour worth a note |

Bans in the last hour come from the growth of `Total banned` in `fail2ban-client status <jail>`. The observation has info severity, and every count is evidence only.

- **Target:** the jail.
- **Evidence:** `bans_last_hour`, `currently_banned`, `total_banned`, `total_failed`.

## `security.new_port`

Watches listening sockets in `/proc/1/net/{tcp,tcp6,udp,udp6}`, which is the host's network namespace even when the agent runs in a container. It falls back to `/proc/net/*`.

- TCP sockets count when they are listening.
- UDP sockets count when they are unconnected and bound outside the ephemeral range in `/proc/sys/net/ipv4/ip_local_port_range`, so client sockets are ignored.
- Loopback listeners are ignored.

The check keeps no list of its own and learns nothing. It reports every non-loopback listener on every run, and the hub decides what is fine, in its [known conditions](../concepts/incidents.md#known-conditions):

- A listener with no known condition opens an incident and notifies, with warning severity. The incident never resolves by itself, not when a later run reports it again and not when the listener stops. Acknowledging it keeps it open; dismissing it closes it. Dismiss as expected and tick **Also make it a known condition** to add the listener to the known conditions for a chosen period or always, with who dismissed it and why. Dismissing without the rule adds nothing.
- A listener that matches a known condition opens no notification and no triage. Its signals are still stored, and shown in the history as quiet.
- On its first run an agent marks what it finds with `first_run`. The hub treats those listeners as first-scan findings: each is an incident marked **First scan**, and you decide on each whether it is a problem or expected (see [known conditions](../concepts/incidents.md#known-conditions)). `POST /api/v1/hosts/{name}/first-scan/accept-known` accepts a host's unreviewed listeners and containers in one step, as known conditions with the note "Found on first run (not reviewed)".

- A port bound on every IPv4 address (`0.0.0.0`) and on every IPv6 address (`[::]`) is one finding: the two listeners share one incident, and a known condition for either one covers both. A listener on a specific address is its own finding. Two incidents that were opened for such a pair before become one: the newer closes into the older.

`expiry_days` is still accepted in an existing config and has no effect.

When the helper's `net.read` group answers, the incident names the process that owns the listener, such as "new listener on 0.0.0.0:22/tcp (sshd)", and the evidence carries its name and process id. Without the helper (an agent without the privilege boundary, such as a root or container agent, or with `net.read` turned off), or when it does not answer, the listener is reported without an owner.

- **Target:** `addr:port/proto`, such as `0.0.0.0:22/tcp` or `[::]:443/tcp`.
- **Evidence:** `address`, `port`, `proto`; `process` and `pid` when the owner is known; `first_run` on the first run.

## `security.listener_gone`

Tells the hub that a listener the agent saw before is no longer there. The check remembers the non-loopback listeners of its previous run. A listener that is missing in two runs in a row is reported once, with warning severity.

- **After a boot:** services and the interfaces they bind to (Docker's bridges, a VPN) come back over minutes. For the first 10 minutes of uptime nothing is reported gone and the listeners from before the boot stay remembered; after that, a listener still missing in two runs in a row is gone.
- **Coming back:** when a listener reported gone is listening again within 7 days, the agent says so and its incident resolves by itself. Back after longer, a person closes the incident.

- **Owner:** when the helper's `net.read` group names the process that owns a listener, the check remembers the name while it tracks the listener. Nothing owns a socket that is gone, so "gone" and "back" name the process last seen on it: "expected listener 0.0.0.0:445/tcp is gone (smbd)". Without the helper they read as before.

- **Target:** the listener, such as `0.0.0.0:22/tcp`. **Evidence:** `address`, `port`, `proto`, `runs_absent`, `gone_noticed_at`; `process` when the owner is known.
- A read failure is never "gone": when none of the listener tables can be read, the run fails and the check keeps what it remembered.
- The hub opens an incident **only** when a known condition for `security.new_port` names that exact listener, or its twin on the other address family (`0.0.0.0` and `[::]` on the same port), on that host (no wildcard, no entry for every host, not expired), and a person wrote or reviewed that entry. That entry is how a person said "this listener is expected". The list the hub records from an agent's first run does not count until it is reviewed: it only says what was there. The incident reads "expected listener ... is gone" and closes when the listener comes back, or when you dismiss it. To stop expecting the listener, delete or edit its known condition through the API (`DELETE` or `PATCH /api/v1/ack-rules/{id}`); dismissing with **always** instead silences future "gone" reports for it.
- When both twins go away, they share one incident, as for new listeners.
- A listener nobody expected going away opens nothing and tells nobody, but the signal is stored with the reason (`not_raised`), so it stays in the host's history.

## Network probes

Probes run from the hub, one per `[[probes]]` entry, and report on the probe's `host`. They are not part of the agent's checks.

### `probe.tcp`

Opens a TCP connection to `host:port` within 5 seconds.

- **Target:** `host:port`.
- **Severity:** warning, or critical with `criticality = "critical"`.
- **Evidence:** `latency_ms` when up; `error` when down.

### `probe.http`

Sends a GET to the URL (following at most 5 redirects) and expects an answer within 10 seconds. It fires with warning severity when:

- the request fails;
- the status is not one of the expected statuses;
- the HTTPS certificate expires within 14 days.

Certificates are verified against the operating system's trust store.

- **Target:** the URL without user info, query or fragment, so a token in the query string never becomes part of a fingerprint.
- **Evidence:** `status`, `latency_ms`, `cert_days_left` (HTTPS), `error`.

### `probe.gateway`

Reads the default route from `/proc/1/net/route` (falling back to `/proc/net/route`) and tries TCP ports 53, 80 and 443 on the gateway at once. Any answer counts, including a refused connection, since the refusal comes from the gateway itself. The hub uses the same test to tell its own network problems from a host's.

- **Target:** none.
- **Severity:** warning when there is no default route or the gateway does not answer.
- **Evidence:** `gateway`, `interface`.

## Command templates

Checks and the agent's read tools run only these commands. A journal call reads one scope (the kernel, units or syslog identifiers), because journalctl combines filters of different kinds with AND. Each program is looked up once in a fixed list of absolute paths, with no `PATH` search. Each value is its own argument and may not start with `-`. Every command has a 15-second timeout and captures at most 2 MiB per stream.

| Template | Program | Arguments |
| --- | --- | --- |
| `journal` | `journalctl` | `--no-pager --output=short-iso --since=-<minutes>min --lines=<n>`, then `--dmesg` or `--unit <unit>` |
| `journal_since_cursor` | `journalctl` | `--no-pager --output=cat --show-cursor`, then `--after-cursor=<cursor>` or `--since=-15min`, then one scope: `--dmesg`, `--unit <unit>` per unit, or `--identifier <id>` per syslog identifier |
| `smartctl_scan` | `smartctl` | `--scan-open --json` |
| `smartctl_all` | `smartctl` | `--all --json --nocheck=standby <device>` |
| `systemctl_show` | `systemctl` | `show --no-pager --property=<props> -- <unit>` |
| `systemctl_failed` | `systemctl` | `list-units --state=failed --no-legend --plain --no-pager` |
| `systemctl_failed_json` | `systemctl` | the same, then `--output=json` |
| `fail2ban_status` | `fail2ban-client` | `status <jail>` |

Slot rules:
- **Unit names:** `[A-Za-z0-9@._:-]`, 1 to 128 characters.
- **Jail names:** `[A-Za-z0-9_-]`, 1 to 64 characters.
- **Syslog identifiers:** `[A-Za-z0-9_.-]`, 1 to 64 characters.
- **Devices:** `/dev/` followed by `[a-z0-9]`.
- **Unit properties:** letters only.
- **Journal cursors:** printable ASCII without spaces, at most 512 characters.
- **Journal reads:** `since` is 1 to 1440 minutes and `lines` is 1 to 500.
