# 0053. Matrix is a kind of notifier

- Status: Accepted
- Date: 2026-12-05

## Context

Incidents and notices can go to a JSON webhook (`[notifiers.<name>]`, [0050](0050-one-way-incident-events-for-notifiers.md)). The maintainer also wants them in a Matrix room. A Matrix room has no URL a plain webhook can post to: a message is an authenticated `PUT` of an event to the homeserver. The need is one-way. Domovoi does not read the room, and nothing said in it can approve or run anything (INV-1).

## Decision

1. **A kind of the existing list.** `[notifiers.<name>]` gains `kind`: `"webhook"` (the default, so every existing config keeps working) or `"matrix"`. A Matrix notifier gets everything a JSON webhook gets: the digest, the quiet-hours summary, the first-findings summary, `domovoi notify test` and the incident events of 0050. It honours `enabled`, `timeout` and `min_severity`, and `allow_http` for its homeserver. Decision 8 of 0050 ("only JSON notifiers receive incident events") now reads: JSON notifiers and Matrix notifiers.
2. **Keys.** A Matrix notifier has `homeserver` (an `https` address, with the same `allow_http` rules as a webhook URL), `access_token` (a secret) and `room_id` (`!id:server`). `url`, `auth` and `secret` are webhook-only. A key of the other kind is refused, and the message names both kinds. A room alias (`#name:server`) is refused with a message that says to use the room id.
3. **Id.** The notifier is `matrix:<name>`; webhooks stay `webhook:<name>`.
4. **Sending.** One `m.room.message` per message, `msgtype` `m.text`, a plain `body` and an HTML `formatted_body` with every piece of text escaped. The request is `PUT /_matrix/client/v3/rooms/{room}/send/m.room.message/{txn}` with `Authorization: Bearer`. The transaction id is the outgoing message id, so a retry is the same event to the homeserver and two messages never share one. The text is built from what the JSON webhook carries: severity word, title, host (incidents), the summary, and a link when `[web] public_url` is set. A 429 is honoured through `retry_after_ms` (or `Retry-After`), cut to 60 seconds, like the other rate limits.
5. **Same guard as a webhook.** No redirects, certificates always verified, proxy settings ignored, names resolved through the destination guard that refuses link-local and metadata addresses.
6. **Unencrypted rooms only.** Domovoi has no Matrix end-to-end encryption. In an encrypted room most clients cannot show its messages. The guide says so.
7. **The access token stays secret.** It is a secret config value (`{ env }`, `{ file }` or stored in the web UI). It is sent only in the `Authorization` header, which is marked sensitive. It never appears in `Debug`, logs, errors, the audit log or the settings API. An error holds the status and, at most, an `M_…` error code from the answer. The rest of the answer is dropped, because a homeserver can echo what it was sent.
8. **Settings API and web.** `NotifierSettings` gains `kind`, `homeserver`, `room_id` and `access_token` (`[set]` or `[unset]`). The Webhooks card of Settings becomes "Webhooks and Matrix", the add form starts with a kind, and a row shows its kind and, for Matrix, the room. The test endpoint works for both kinds.

## Out of scope

A Matrix bot (buttons, reactions, commands), encrypted rooms, reading the room.

## Consequences

- One more outgoing destination with no new way in: nothing in the room reaches Domovoi.
- A homeserver that is not reachable, or a bot that is not in the room, shows up as the same "Delivery to matrix:<name> is failing" advisory as a webhook.
- `url` is now optional in the config, and a webhook without one is reported at its path by validation instead of by the parser.
