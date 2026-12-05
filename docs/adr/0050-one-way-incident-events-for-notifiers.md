# 0050. Notifiers receive one-way incident events

- Status: Accepted
- Date: 2026-12-05

## Context

Notifiers (the Discord webhook and the JSON webhooks from `[notifiers.<name>]`) receive digests, quiet-hours summaries, join summaries and tests. Incident cards, updates, thread replies and resolutions go only to `ChatGateway`s: `Delivery::actions` returns early when there are none. A hub with only a JSON webhook never hears that an incident opened. `ARCHITECTURE.md` section 6 already calls a notifier a "one-way message (digest, alert)", but the alert does not exist.

What the code gives us:

- `incident_events` has a monotonic `seq`, and the engine emits opened, escalated, reopened and resolved events (`EventKind`). The `notify` module plans per incident, in order (`Dispatcher::in_order`), and holds alerts during quiet hours.
- `notify_state` holds per-platform chat references for gateways only. Notifiers keep no per-incident state, so after a restart nothing says what a notifier has already been told.
- `OutboundMessage` carries a `kind` and an `OutboundMessageId` that stays the same across retries. The JSON webhook sends it as `Idempotency-Key` and `id`. `Delivery::retry` gives up at once on `Rejected` and honours `retry_after`.
- The digest, the quiet summary and the join summary count as sent when any notifier accepts (`send_all` returns a count). A destination that failed gets no catch-up. A notifier whose `min_severity` filters a message returns `Ok`, so it counts as having accepted. If a join summary reaches only a webhook, the findings are marked summarized and the gateway never posts their cards.
- Hard rule 3 and INV-1: notifiers are one-way. Nothing a notifier receives can approve or run anything.

## Decision

1. **Events.** A notifier receives four events: `incident.opened`, `incident.escalated` (severity rose; the payload carries the previous severity), `incident.reopened` and `incident.resolved`. Acks, mutes, folded signals and triage results are not events. A triage verdict is not an event: the card shows it for people, and a notifier that wants it follows the link.
2. **Payload.** The PR 19 envelope gains the new `kind` values and one `incident` object: `id`, `host`, `severity`, `previous_severity` (escalations only), `title`, `status`, `sequence` (the `incident_events.seq`) and `occurred_at`. `title`, `severity` and `url` use the existing envelope fields, and `url` links to the incident page. `markdown` is one line, `[severity] title on host`. The payload does not carry the triage summary, evidence or log excerpts: they can hold host data, and the webhook is a lower-trust channel than the signed-in UI. The new fields are additive, so `version` stays 1, and receivers must ignore fields they do not know. `kind_name` gains the four names; `MessageKind` gains four variants (it is already `non_exhaustive`).
3. **Quiet hours.** Events for incidents held by quiet hours are dropped, not delayed, and the quiet summary covers them, as it does for cards. A notifier that never received `incident.opened` for an incident (held, summarized, below `min_severity` throughout, or older than the feature) receives none of its later events. A held incident that is still open when quiet hours end gets its card from the gateway as today; for notifiers the opened event goes out then, because the incident was not summarized.
4. **Delivery marker.** A new migration adds `notifier_events(notifier TEXT, incident_id TEXT, last_seq INTEGER, last_kind TEXT, sent_at INTEGER, PRIMARY KEY (notifier, incident_id))`, a new file after the last migration, per rule R13. After a successful send, or a skip by `min_severity`, the marker moves to that event's `seq`; `announced` becomes 1 only on a real send. After a restart the hub replays `incident_events` with `seq` above each marker, in order. The event's message id is derived from (notifier name, `seq`) as a UUIDv5, not a fresh UUIDv7, so a send that succeeded just before a crash is repeated with the same `Idempotency-Key` and `id`. The ordering is therefore at-least-once on the wire and exactly-once for a receiver that honours the key. Markers go when the incident is purged.
5. **Ordering and dedup.** Events of one incident go to one notifier one at a time, in `seq` order, under the existing per-incident sequencer. The dedup key is (notifier, incident, `seq`). A failed event blocks later events for that incident and that notifier only; other incidents and other notifiers go on. A `Rejected` answer advances the marker and raises the advisory, so a misconfigured endpoint cannot block forever. Other failures retry on the next tick. An event still undelivered after 24 hours is dropped with an advisory.
6. **Flood control.** Each notifier gets at most 30 events a minute, counted on the injected clock. Past that, events wait for the next tick; the marker is durable, so nothing is lost and nothing needs a queue of its own. A waiting `incident.escalated` that a later escalation of the same incident supersedes is skipped. Opened, reopened and resolved events are never skipped. Hosts that join in one batch are already coalesced into the join summary.
7. **The "one notifier is enough" rule (R2 F8).** It stays for the digest and the quiet summary: they are repeated daily or on the next quiet period, and a catch-up per destination would resend old text. Incident events are tracked per notifier, by decision 4. The join summary changes: it marks findings as summarized only when a notifier that `replaces_held_cards()` accepted it, or when no gateway is configured. A JSON webhook (which answers `false`) gets the summary as an extra copy and never stands in for the cards a gateway would post. If no such notifier accepts, the existing give-up path posts the cards. A `min_severity` skip no longer counts as an acceptance for that purpose.
8. **Which notifiers.** Only JSON notifiers receive incident events. The Discord webhook does not: cards need buttons, edits and threads that a one-way webhook cannot keep, and with the bot on it would duplicate them. The bot acting as the Discord notifier already posts cards.
9. **`min_severity`.** It applies to each event's own severity. A skipped event moves the marker but leaves `announced` at 0. Events after the first real send flow regardless of severity, so a receiver that was told an incident opened always hears it resolved. An escalation that crosses the threshold is the first real send and goes out as `incident.escalated` with `previous_severity` below the threshold. Receivers must not assume `opened` comes first.
10. **Test plan.** In the hub: a gate test that a notifier receives only `OutboundMessage`s and that no `Interaction`, callback or approval path is reachable from a notifier. Restart recovery with the fake clock: a crash before the marker moves repeats the same id; a crash after skips the event; an incident that opened while the hub was down is sent once on start. Quiet hours: a held incident sends nothing and no later events. Ordering and rate: events arrive in `seq` order, the 31st event in a minute waits, a superseded escalation is skipped. `min_severity`: the cases of decision 9. Join summary: a webhook-only acceptance with a gateway present leaves the cards to be posted. The payload tests pin the JSON of each kind and that no triage text appears.

`ARCHITECTURE.md` needs no change from this ADR: section 6 already says notifiers are one-way and says "(digest, alert)". PR 24 brings the wording in line with what is built, with the maintainer's sign-off.

## Consequences

- A hub with only a JSON webhook can alert on incidents, and the receiver cannot answer back: INV-1 holds because nothing in the path takes input from a notifier.
- One new table and one migration. Cost is one marker write per event per notifier.
- Redacted triage text never leaves in the event, so a receiver wanting detail follows the link and signs in.
- A receiver can see the same event twice only if it ignores `Idempotency-Key`.
- The join summary rule can send findings as cards when only a webhook accepted the summary, where it used to stay silent on the gateway.
- Escalating across a `min_severity` threshold shows up as an event for an incident the notifier never saw opened, so receivers must not assume `opened` comes first.

## Alternatives considered

- **Events and payload:** a triage verdict as an event, or the triage summary inside the payload, lost because the text can hold host data and arrives later than the alert people need. Acks and mutes as events lost as noise for a one-way channel.
- **Quiet hours:** delaying held events to the end of quiet hours lost because it replays stale alerts and sends an opened and resolved pair for an incident that is gone; the summary already covers them.
- **Marker:** a single per-notifier cursor on `incident_events.seq` lost because one blocked incident would hold every other one. Reusing `notify_state` lost because it is keyed by platform for gateways and serialised as one blob per incident. A fresh UUIDv7 per send with a write-ahead row lost for needing two writes per event.
- **Flood control:** coalescing every pending event into one message lost because opened and resolved must stay individually deliverable. Dropping the excess lost because an alert would vanish silently. No cap lost because a noisy host could make a receiver rate-limit us.
- **F8:** per-notifier tracking for summaries too lost because it would resend old summaries after an outage. Keeping the rule unchanged for the join summary lost because it hides findings from the gateway.
- **Discord webhook events:** sending short opened and resolved lines there lost because it duplicates the bot's cards and cannot update them.

## Amendment (2026-12-05)

The JSON webhook answers `true` to `replaces_held_cards()`, and the quiet summary relies on that, so decision 7 is built differently from how it reads. The join summary counts a notifier as a stand-in for the cards when `replaces_held_cards() && !receives_incident_events()`, which a JSON webhook never satisfies.

Each notifier gets a baseline marker the first time the hub runs with it. Incidents whose events are older than the baseline are not announced to it, so enabling a notifier or upgrading does not announce incidents that are already open.

An incident event that a maintenance window or an ack rule suppresses for people is dropped for notifiers too.
