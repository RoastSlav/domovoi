# Reading the hub and agent log

The hub and the agent write one line per notable event to standard error (the journal, under systemd; `docker logs`, in a container). Every line is `key=value` text, so you can search it. `--log-format json` writes the same fields as JSON, and `--log-level domovoi_hub=debug` turns up one part. See the [command line](../reference/cli.md) for the flags.

Each line should answer who did it, what it was trying to do, what happened and why. If one does not, that is a bug worth reporting.

## What starts a run

| Line | Meaning |
| --- | --- |
| `domovoi hub starting` | One line with `version`, `commit`, `config_file`, `data_dir`, `web_bind`, `agent_bind`, `public_url`, `tls_fingerprint`, `settings_revision`, `settings_from_file_or_env` and `user`. `settings_from_file_or_env` lists setting names only, as `key(file)` or `key(env)`; those cannot be edited in the web UI. Values are never printed. |
| `ready: listening for the web UI and for agents` | The sockets are open. |
| `domovoi agent starting` | The agent's build, host name and id, `hub_url`, `config_file`, `state_dir`, `user` and how many checks are on. |

## Requests and the request id

Every API response carries an `x-request-id` header. Every line the hub logs while serving that request shows the same id in front of the message, as `request{request_id=... method=POST path=/api/v1/...}`, and the request ends with one `request` line with `status`, `user` and `duration_ms`. When someone reports "it said internal error", ask for the id (browser developer tools, Network tab, the response headers) and search the log for it: the lines with that id are everything the hub did and logged for that click.

Successful requests are logged at `debug`, so the default log is not one line per page poll. Refusals (`401`, `403`, `429`) are `warn`, and so are `502` (a chat message that was not delivered), `503` (no model is configured) and `504`: the person asked for something that did not happen, but the hub is not at fault. `400`, `404` and `409` are `info`. Only an unexpected `500` is `error`.

## Sign-in and approvals

| Line | Meaning |
| --- | --- |
| `failed login ip=... username="..." reason="wrong password"` | The name exists, the password did not match. |
| `failed login ... reason="unknown user"` | No account has that name. The browser sees the same answer in both cases. |
| `too many failed logins; ... locked out` | Written once, when the lockout starts, with `lockout_secs`. |
| `failed password confirmation ip=... username=...` | A change that needs your password was refused; the request line in front names the route. |
| `audit row recorded seq=... kind=... actor=... subject=...` | Every audit row (settings changes, rules, policy, packages, restores, approvals, skill changes, backups) leaves one pointer line. Look the row up by `seq` in the [audit log](audit.md). The details are not in the log, because they can hold values that must not be there. |

## Webhooks

`webhook request rejected hook="..." source=... status=... reason="..." suppressed=N` explains each refusal: `401` (no signature or bearer header, or it does not match), `413` (body too large), `400` (the body is not a valid payload of the configured kind), `404` (no hook with that name), `422` (no usable host), `429` (rate limit). One line per hook and status every 10 seconds; `suppressed` counts the repeats held back. The secret and the body are never printed.

## Agents

| Line | Meaning |
| --- | --- |
| `agent enrolled host=... host_id=... agent_id=...` | A new agent finished enrolling. `enrollment invite created` names the person who made the invite. |
| `agent connected host=... host_id=... session=... peer=... agent_version=...` | A session started. |
| `agent handshake failed peer=... host=... host_id=... agent_id=... reason="..."` | An agent was refused. The reason is a sentence: the enrollment token is not one this hub issued, was already used, or expired before it was used (the log says which; the agent is told only that the token is not valid);  the agent was revoked or replaced; the hub does not know the agent id; the signature did not verify; the protocol versions differ. `host` and `host_id` are `-` when the hub could not tell which host it was. The same refusal from the same address is written once per 10 seconds, with `suppressed=N` counting the rest, so a scanner cannot flood the log. |
| `agent connection refused before the handshake peer=... reason=... suppressed=N` | `info`, once per address per 10 seconds. A connection to the agent port failed TLS or the WebSocket upgrade before any agent frame: a scanner, a plain HTTP client, or an agent that pins a different hub certificate than this hub's. If your agent cannot connect, check its pinned fingerprint against the hub's. |
| `agent disconnected after 3h12m` | The agent went away. Informational; `reason` says whether it closed cleanly or just vanished (stopped, killed, network lost). |
| `agent stopped answering after ...` | It missed three heartbeats in a row. |
| `agent connection failed after ...` / `agent session ended on a protocol error after ...` | A TLS failure or a message the hub could not accept. `reason` has the library text with its links removed. |
| `could not accept an agent connection ... suppressed=N` | The agent port could not take a connection. Written once, then once every 10 seconds with a count, and the hub pauses 0.1 to 1 second between failures. "Too many open files" means the open-file limit is too low. |
| `refused an agent connection: too many connections have not finished the handshake ... peer=... pending_from_peer=N limit_per_peer=8 limit_total=64 suppressed=N` | The agent port holds at most 64 connections (8 per address) that have not yet finished TLS and the handshake, and drops one that has not within 5 seconds. A scanner or a stuck client opened more; the connections are closed at once. One line per 10 seconds. It is only a problem if real agents are refused. |
| `the open-file limit is low soft=... hard=... recommended=4096` | Written once at start when the process may open fewer than 4096 files. Every connection is one descriptor; raise it with `LimitNOFILE=65536` (the shipped unit does) or `--ulimit nofile=65536:65536`. The banner also carries `open_files_soft_hard=`. |
| `refused a web connection: too many open connections ... peer=... open_from_peer=N limit_per_peer=128 limit_total=512 suppressed=N` | The web port holds at most 512 connections (128 per address) and closes one that has not sent a complete request header within 10 seconds, a keep-alive connection waiting for its next request included. Behind Docker's NAT or a reverse proxy every client comes from one address, so one flooding client can fill that address's 128 places for everyone behind it; the limit is effectively global for that address. Four things soften it: when an address is over its limit, a new connection from it closes that address's oldest connection that has sent no request yet (idle or half-sent, at least 100 ms old), so a health probe or a person behind the same NAT as a flood of idle connections still gets in;  a peer listed in `[web] trusted_proxies` is exempt from the per-address limit (the total of 512 still holds, and the hub cannot tell the clients behind it apart at accept time); 16 reserve places take a connection that arrives when its address or the port is full, serving only `GET /healthz`, `GET /readyz` and requests that carry a session cookie, with a 3 second header timeout; and 16 more places are for loopback peers only, such as the hub's own health check. One line per 10 seconds. |

On the agent side:

| Line | Meaning |
| --- | --- |
| `could not reach the hub hub=... attempt=N next_retry_in_secs=... next_retry_at=... suppressed=N reason="..."` | The first failure of an outage is logged at once. While it lasts, one line every 5 minutes with the number of attempts held back. |
| `connected to the hub session=... hub=... hub_version=... offline_for=...` | The link is up; `offline_for` says how long it was down and `failed_attempts` how many tries it took. |
| `the hub link dropped; reconnecting session=... uptime=... reason="..."` | The open session ended. When the hub closed it (a restart or upgrade) the line is `the hub link closed` at `info`. |

## Settings, chat and backups

| Line | Meaning |
| --- | --- |
| `settings saved revision=N actor=... keys=a,b restart=true` | Who changed which settings (names only, never values). Then either `the hub is back with the new settings revision=N`, or `the new settings could not be applied; the previous settings are restored` / `the hub did not start with the new settings; rolling back` with the reason. |
| `chat gateway stopped; chat on this platform is off until the hub is restarted, it does not retry` | `error`, once. The gateway gave up for good (usually a refused bot token or a missing intent). Fix it and restart the hub. The line carries Discord's close code and what it means (`close code 4004: the bot token was refused`, `close code 4014: ... turn on the Message Content intent`); the gateway also logs every close with `code=`, `reason=` and `meaning=`. |
| `chat gateway is not connected platform=discord reason=...` / `chat gateway connected platform=discord` | One line each time the gateway's state changes, not one per error. While it is not connected there is an advisory "Discord is not connected"; the gateway reconnects by itself with a growing pause. After `chat gateway stopped` the advisory reads "Discord is disconnected", and the `last_apply` of the settings (`GET /api/v1/settings`) carries a `warnings` entry saying the gateway failed to start, so a save that looked fine says what broke. |
| `nightly backup written path=... size_bytes=...` | A backup succeeded. `nightly backup failed reason=...` is the failure, and it raises an advisory. |
| `a model's security verdict or wording was refused model_verdict=EXPECTED rule=... reason="..."` | The guard replaced what the model said about a security event. `rule` is `expected_is_a_persons_decision`, `verdict_needs_a_tool_result` or `claims_without_evidence`; `verdict_now` is what the incident shows instead. |

## The setup link

When no account exists, the hub gives the one-time setup link to the person starting it, and keeps it out of the log: in a container and under systemd standard output is the log, so the link would stay there. On a terminal outside a container the hub prints it; anywhere else it writes it to `setup-link.txt` in its data directory (mode 0600) and prints only that path. The structured log records the destination and the first eight characters of the token, as `delivered_to` and `token_prefix`, so you can tell which link a line is about. The file is removed the moment the account is created (and at the next start if the hub was stopped first). When `[web] public_url` is unset, the console line also says to replace the link's address (for example `127.0.0.1:7420`) with the one you reach the hub on.
