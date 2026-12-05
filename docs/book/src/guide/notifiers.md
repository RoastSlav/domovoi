# Notifiers

A notifier sends one-way messages to a URL you choose or to a Matrix room: the daily digest, the quiet-hours summary, the summary of a new host's first findings, incident events, and `domovoi notify test`. Use a webhook for ntfy, Home Assistant, n8n or any receiver that accepts JSON, and [Matrix](#matrix) for a room. They are not chat: a notifier cannot approve anything, and nothing a receiver answers is ever read.

Discord keeps working as before. Notifiers are in addition to it.

Alerts from other tools coming in are a different thing, the [webhooks](webhooks.md) section.

## In the web UI

Open **Settings**, **Notifications**, **Webhooks and Matrix**. Each notifier is a row: its name, its kind, how it proves itself (for Matrix, the room), the lowest severity it is sent, and whether its address and secret or access token are saved. They are never shown again once saved.

- **Add a notifier** starts with the kind, JSON webhook or Matrix. A webhook takes a name, the address, the proof and its secret, the severity and the timeout. A Matrix room takes a name, the homeserver, the access token, the room id, the severity and the timeout. **Turn off**, **Turn on** and **Remove** change a notifier. These are unsaved changes like any other in Settings, and **Undo** takes one back.
- Saving any of them asks for your password, because it changes where incidents are sent.
- **Test** sends a test message and shows the receiver's answer in one line with how long it took, never what the receiver sent back. A saved notifier is tested at once. With unsaved values, Test asks for your password first, because it posts to an address that is not saved yet.
- A notifier set in `hub.toml` or the environment shows a lock and is changed there.

## Configuration

Each `[notifiers.<name>]` table adds one. Names use lowercase letters, digits, `-` and `_`. `kind` is `"webhook"` (the default, so every existing table keeps working) or `"matrix"`. The notifier shows up as `webhook:<name>` or `matrix:<name>` in the log, in `domovoi notify test` and in the "Delivery to ... is failing" advisory, so each one succeeds or fails on its own.

```toml
[notifiers.ntfy]
url = { env = "DOMOVOI_NTFY_URL" }     # often contains a token, so it is a secret
auth = "bearer"                         # "none" (default), "bearer" or "hmac"
secret = { env = "DOMOVOI_NTFY_TOKEN" } # required unless auth = "none"
min_severity = "warning"                # optional: skip anything below this (see "Incident events")
timeout = "15s"                         # 1s to 60s
```

`url`, `auth` and `secret` belong to webhooks; `homeserver`, `access_token` and `room_id` to Matrix. A key of the other kind is refused with a message naming the kind. `enabled`, `timeout`, `min_severity` and `allow_http` work for both.

Every key is in the [configuration reference](../reference/configuration.md). Settings can come from `hub.toml` or the environment.

## Matrix

A Matrix notifier posts every message to one room, the same ones a JSON webhook gets: the digest, the summaries, incident events and tests. It is one-way: no buttons, no commands, and nothing said in the room is read.

1. **Make a bot account** on your homeserver, for example `@domovoi:matrix.example.org`.
2. **Get its access token.** In Element, sign in as the bot, open **All settings**, **Help & About**, **Advanced**, and copy the **Access token**. Do not sign out of that session afterwards, or the token stops working.
3. **Invite the bot to the room** and accept the invitation as the bot.
4. **Copy the room id.** In Element, open the room, then **Room settings**, **Advanced**: the **Internal room ID** looks like `!abc123:matrix.example.org`. A room alias such as `#general:matrix.example.org` does not work and is refused.

```toml
[notifiers.room]
kind = "matrix"
homeserver = "https://matrix.example.org"
access_token = { env = "DOMOVOI_MATRIX_TOKEN" } # a secret
room_id = "!abc123:matrix.example.org"
min_severity = "warning"                         # optional, as for a webhook
```

Only rooms that are not encrypted work. Domovoi sends plain messages, and in an encrypted room most clients show them as undecryptable or not at all.

A message is one `m.text` message with a plain text body and the same text as HTML: the severity and title, the host for an incident, the summary, and a link when `[web] public_url` is set (the incident page for an incident event). Each message is sent with its own transaction id, the message id, so a message that is retried is not posted twice. When the homeserver answers 429, Domovoi waits for its `retry_after_ms` (at most 60 seconds) and tries again. A refusal such as 403 (the bot is not in the room) is reported with the status and the homeserver's `M_…` error code, nothing else.

The access token never appears in logs, errors, the audit log, the API or the web UI, and is not shown again once saved.

## Safety

- The URL (for Matrix, the homeserver) must be `https`. Plain `http` is accepted for loopback and private addresses (`127.0.0.1`, `192.168.x.x`, `10.x.x.x`), and for any other address only with `allow_http = true`.
- Link-local and cloud metadata addresses (`169.254.0.0/16`, `fe80::/10`) are always refused, after the name is resolved.
- Redirects are not followed, and there is no option to skip certificate checks.
- The URL, the secret and the access token never appear in logs, errors or advisories.

## What is sent

One `POST` per message, with `Content-Type: application/json`:

```json
{
  "version": 1,
  "id": "01920000-0000-7000-8000-000000000001",
  "kind": "digest",
  "hub": "home",
  "sent_at": "2026-11-01T08:00:00Z",
  "title": "Daily digest for 2026-11-01",
  "severity": null,
  "markdown": "- nas: healthy, nothing changed",
  "url": "https://domovoi.example.net/"
}
```

- `kind` is `digest`, `quiet_summary`, `join_summary`, `test` or one of the four incident events below. Treat any other value as informational.
- `severity` is `info`, `warning`, `critical` or `null`.
- `url` is `[web] public_url`, or `null` when it is not set.
- `Idempotency-Key` carries the same `id`. A retry sends the same `id`, so drop a message whose `id` you already handled.

## Incident events

Every notifier, webhook or Matrix, is also told when an incident opens, rises in severity, reopens and resolves. The Discord webhook is not: cards need buttons, edits and threads, and the Discord bot already posts them.

| `kind` | When |
|---|---|
| `incident.opened` | an incident is confirmed |
| `incident.escalated` | its severity rose; `incident.previous_severity` says from what |
| `incident.reopened` | a resolved incident fired again |
| `incident.resolved` | it cleared, or someone dismissed it |

Acknowledging, muting, folded signals and triage results are not events. The body is the one above plus an `incident` object, and `version` stays 1, so ignore fields you do not know:

```json
{
  "version": 1,
  "id": "f184506c-20e4-5b37-856b-289ad3bba372",
  "kind": "incident.escalated",
  "hub": "home",
  "sent_at": "2026-11-01T08:00:00Z",
  "title": "Disk almost full",
  "severity": "critical",
  "markdown": "[critical] Disk almost full on nas",
  "url": "https://domovoi.example.net/incidents/01920000-0000-7000-8000-0000000000aa",
  "incident": {
    "id": "01920000-0000-7000-8000-0000000000aa",
    "host": "nas",
    "severity": "critical",
    "previous_severity": "warning",
    "title": "Disk almost full",
    "status": "open",
    "sequence": 42,
    "occurred_at": "2026-11-01T07:59:30Z"
  }
}
```

The body never carries the triage summary, evidence or log lines, because they can hold host data and a webhook is a lower-trust channel than the signed-in UI. Follow `url` for the detail.

- **Order and repeats.** Each notifier is tracked on its own, and the events of one incident arrive in `sequence` order. After a restart Domovoi carries on where each notifier stopped, and an event it cannot tell was received is sent again with the same `id` and `Idempotency-Key`, so drop an `id` you already handled. A failed event is tried again on the next tick and holds back only that incident's later events. A refused one (4xx) is skipped with an advisory, and an event still undelivered after 24 hours is dropped with one.
- **Quiet hours.** Events of incidents held for quiet hours are dropped, not delayed: the quiet summary covers them. An incident that is still open when quiet hours end is announced then. A notifier that never heard an incident opened (held, summarized in a host's join summary, or older than the notifier) hears none of its later events.
- **`min_severity`.** It applies to each event's own severity. Once you have been told about an incident, its later events always arrive, so an incident you heard open you also hear resolve. An escalation that crosses the threshold is the first event you get, with `previous_severity` below it, so do not assume `incident.opened` comes first.
- **Rate.** At most 30 events a minute per notifier. The rest wait for the next tick, in order. A waiting `incident.escalated` that a later escalation of the same incident replaces is skipped. Opened, reopened and resolved events are never skipped.

## Authentication

With `auth = "bearer"`, every request carries `Authorization: Bearer <secret>`.

With `auth = "hmac"`, every request carries two more headers, the same ones inbound webhooks use:

```text
X-Domovoi-Timestamp: 1793520000
X-Domovoi-Signature: sha256=<hex digest>
```

The signature is HMAC-SHA256, keyed with the secret, of the timestamp, a dot, and the exact request body. To verify a request:

1. Read the raw body, before any JSON parsing.
2. Compute `HMAC-SHA256(secret, timestamp + "." + body)` and compare its hex digest with the header, in constant time.
3. Refuse a timestamp more than five minutes from your clock.

In Python:

```python
import hashlib, hmac, time

def verify(secret: bytes, headers, body: bytes) -> bool:
    stamp = headers["X-Domovoi-Timestamp"]
    expected = "sha256=" + hmac.new(secret, stamp.encode() + b"." + body, hashlib.sha256).hexdigest()
    fresh = abs(time.time() - int(stamp)) <= 300
    return fresh and hmac.compare_digest(expected, headers["X-Domovoi-Signature"])
```

## Failures

| The receiver answers | Domovoi |
|---|---|
| any 2xx | counts it as delivered |
| 429 | waits for `Retry-After` (Matrix: `retry_after_ms`), at most 60 seconds, then tries again |
| 408, 5xx, or no answer | tries again, a few times, with a growing pause |
| any other 4xx | gives up at once: the URL or credentials are wrong |

When every attempt fails, an advisory "Delivery to webhook:`<name>` is failing" (`matrix:<name>` for a Matrix room) appears, and clears the next time a message gets through. Check a notifier any time with `domovoi notify test`.
