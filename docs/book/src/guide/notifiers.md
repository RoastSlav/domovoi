# Notifiers

A notifier sends one-way messages to a URL you choose: the daily digest, the quiet-hours summary, the summary of a new host's first findings, and `domovoi notify test`. Use one for ntfy, Home Assistant, n8n or any receiver that accepts JSON. They are not chat: a notifier cannot approve anything, and nothing a receiver answers is ever read.

Discord keeps working as before. Notifiers are in addition to it.

Alerts from other tools coming in are a different thing, the [webhooks](webhooks.md) section.

## Configuration

Each `[notifiers.<name>]` table adds one. Names use lowercase letters, digits, `-` and `_`. The notifier shows up as `webhook:<name>` in the log, in `domovoi notify test` and in the "Delivery to ... is failing" advisory, so each one succeeds or fails on its own.

```toml
[notifiers.ntfy]
url = { env = "DOMOVOI_NTFY_URL" }     # often contains a token, so it is a secret
auth = "bearer"                         # "none" (default), "bearer" or "hmac"
secret = { env = "DOMOVOI_NTFY_TOKEN" } # required unless auth = "none"
min_severity = "warning"                # optional: skip anything below this
timeout = "15s"                         # 1s to 60s
```

Every key is in the [configuration reference](../reference/configuration.md). Settings can come from `hub.toml` or the environment.

## Safety

- The URL must be `https`. Plain `http` is accepted for loopback and private addresses (`127.0.0.1`, `192.168.x.x`, `10.x.x.x`), and for any other address only with `allow_http = true`.
- Link-local and cloud metadata addresses (`169.254.0.0/16`, `fe80::/10`) are always refused, after the name is resolved.
- Redirects are not followed, and there is no option to skip certificate checks.
- The URL and the secret never appear in logs, errors or advisories.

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

- `kind` is `digest`, `quiet_summary`, `join_summary` or `test`. Treat any other value as informational.
- `severity` is `info`, `warning`, `critical` or `null`.
- `url` is `[web] public_url`, or `null` when it is not set.
- `Idempotency-Key` carries the same `id`. A retry sends the same `id`, so drop a message whose `id` you already handled.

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
| 429 | waits for `Retry-After` (at most 60 seconds), then tries again |
| 408, 5xx, or no answer | tries again, a few times, with a growing pause |
| any other 4xx | gives up at once: the URL or credentials are wrong |

When every attempt fails, an advisory "Delivery to webhook:`<name>` is failing" appears, and clears the next time a message gets through. Check a notifier any time with `domovoi notify test`.
