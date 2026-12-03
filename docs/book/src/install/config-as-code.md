# Advanced: config as code

A hub needs no configuration file. Everything except three bootstrap settings can be set in the web UI, and most installs never need anything else. If you manage machines as code, you can still drive every setting from `hub.toml` and environment variables. Values you set that way win over the UI, and the UI shows them read-only.

## Where a setting comes from

Each setting comes from the highest layer that sets it:

1. Built-in defaults.
2. Values saved in the web UI.
3. `hub.toml`.
4. `DOMOVOI_*` environment variables.

A field set in the file or the environment is read-only on the Settings page: it carries a lock with where it is set (`hub.toml`, or the variable's name), and you change it there.

The Settings page lists its groups on the left (Hub, Notifications, Models, Incidents & actions, Alert sources, Data & backups, About), and each has its own address, such as `/settings/notifications`. A strip at the top says how the hub is: healthy, restarting, not ready, a change that was undone, or a finding to look at, with a link to the setting that fixes it when there is one. A card that can be switched off (the Discord bot, the daily digest, triage, operations, packages, update checks) leads with its switch and folds the rest away while it is off; switched on, it names anything it still needs before it can run.

Changes are kept per group, and switching groups keeps them. A group with unsaved changes shows their count in the list, and each changed field has **Undo**. The bar at the bottom shows the count. **Review and save…** lists every change, before and after, and asks for your password when a change needs it. **Save and restart** then saves and restarts the hub. The bar follows the restart until the hub says "Applied" with the new revision, or "Not applied" with the reason, in which case the previous settings are back and your changes stay on the page. A value the hub does not accept is marked under its field. A saved token or key is never shown: its field says "Saved" or "Not set", with **Replace** or **Set**. Cards that talk to something outside the hub can try the connection with the values on the page before you save: **Ask the model** and **Show its models** for a model, **Send a test message** for Discord, **Ping it now** for the heartbeat, and **Preview the digest** for the daily digest.

## Bootstrap settings

These are needed before the hub can open its database, or could lock you out of the UI if they were wrong. They are only read from the file or the environment, never from the UI:

| Setting | Variable | Default |
| --- | --- | --- |
| `hub.data_dir` | `DOMOVOI_HUB__DATA_DIR` | `/var/lib/domovoi` |
| `web.bind` | `DOMOVOI_WEB__BIND` | `127.0.0.1:7420` |
| `agent_server.bind` | `DOMOVOI_AGENT_SERVER__BIND` | `0.0.0.0:7421` |

## Environment variables

Any scalar setting can be set with `DOMOVOI_<SECTION>__<KEY>`, using a double underscore between levels. For example, `DOMOVOI_NOTIFY__DIGEST__TIME=08:00` sets `[notify.digest] time`. Lists and tables need the file. In single-box mode the hub and the local agent share one environment, and each ignores the other's sections.

## Secrets

In `hub.toml` a secret is never written inline. It names where the value lives:

```toml
[discord]
bot_token = { env = "DISCORD_BOT_TOKEN" }
webhook_url = { file = "/run/secrets/discord_webhook" }
```

Secrets entered in the web UI are encrypted in the database with the key in `<data_dir>/secret.key`. See [Backups](../reference/backup.md) for why that key needs its own backup.

## Checking a file

```sh
domovoi check config /etc/domovoi/hub.toml
```

This reports every problem with its path, for example `error: notify.digest.time: …`. The command tells a hub file from an agent file by its `[hub]` or `[agent]` table. A file with neither needs `--kind hub` or `--kind agent`. A secret that names an environment variable is an error until that variable is set in the shell that runs the check. `examples/hub.toml` is a short commented starting point; `examples/hub.full.toml` shows every option with its default.

## Agents

`domovoi agent enroll` writes `agent.toml` when it does not exist. It holds only what the agent needs to reach the hub and read the host: its name, the hub's address and its directories. Check settings (enabled, interval, thresholds) are managed per host on the host's Checks tab. They are sent to the agent live, on top of anything `agent.toml` sets. Skill manifests stay files on the agent's host; the hub never sends executable content to an agent.
