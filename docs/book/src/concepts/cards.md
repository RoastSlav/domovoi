# Verdicts, cards and threads

Every incident gets one card and one thread. Repeats, reminders and the resolution go into the thread, not into new messages.

## The card

A card is short enough to read on a phone, at most eight lines:

```text
**[ACTION NEEDED] nas**
plex is crash-looping after the 1.41 image update
- restarts: 7 in 10 minutes
- last error: migration 42 failed
Next: Pin the previous image tag and restart.
```

- **Security events:** triage never calls a `security.*` event EXPECTED: only a person does, with a known condition or by dismissing the incident. Such a verdict becomes ACTION NEEDED. FIXED needs a cited tool result; otherwise it is lowered to MONITOR. In both cases the headline, summary and next step are rewritten to match, and the details keep the model's own text, marked as not accepted.
- **Every security event is triaged on its own evidence.** A cached report is never used for a `security.*` check, an earlier incident is not evidence, and an incident that reopens starts without a verdict. A stored EXPECTED verdict that no person gave is withdrawn when the hub starts.
- **Later security events:** when events arrived after the run behind the report, the first bullet says how many the verdict does not cover and what the latest was.
- **Blind checks:** a card for a check that cannot read the journal says why, and its next step is the fix.
- **Badge:** the triage verdict (ACTION NEEDED, MONITOR, EXPECTED, FIXED) or, before triage, the severity. A resolved card keeps its badge and is marked as resolved; the web UI shows the verdict and the state (such as Resolved) side by side.
- **Headline:** one line, at most 120 characters.
- **Up to three bullets:** evidence from triage, or from the latest signal when there is no triage yet.
- **One next step,** when triage suggests one.
- **Links:** an incident triage thinks is caused by another says `Probably caused by: … (confirm or say not related)` and gets **Confirm cause** and **Not related**. One that follows its cause says `Follows: …` and keeps **Not related**. A cause lists what follows it: `Also affected: …`.
- **Buttons:** Ack and Mute 1 h while the incident is active (once acknowledged the card says "Acknowledged" and drops Ack; once muted it says "Muted until HH:MM UTC" and drops both; a press that comes too late is answered in plain words such as "Already muted until 23:35 UTC."), Details for the full reasoning, and Approve and Deny for each proposed step. Each button names the skill and the host, and the card lists the skill, host, risk, every argument, the first characters of the plan hash and when the approval expires. The first six characters of the plan hash travel with the press as a staleness check; they do not replace the dispatch-time check of the full plan.
- **A plan block for each waiting step,** written from the stored step rather than the model's text: the skill, the host, the arguments, the risk, the short plan hash and when the approval window closes. It comes before any model prose, so you read what will run first.

Alerts never wait for triage: a card without triage shows the severity, the incident title and the signal's evidence, and is updated when triage finishes.

Destructive steps, and steps whose risk is unknown, never get an approve button. Their card links to the web UI, where they need a typed confirmation. A step without a chat approval token also gets the link instead of buttons. A step whose arguments are too long to show in the card gets only the link too.

## The thread

| When | What is said |
| --- | --- |
| The problem comes back after a lull | `Back after 45m quiet: plex restarted 7 times in 10 minutes (5th time in 2h 10m)`, at most once every 30 minutes. Returns in between are counted (`+2 more`). A problem that simply goes on says nothing more: a check that keeps failing every minute, an hourly check that keeps failing, and an Alertmanager alert it resends are all the same problem still there, which the card already shows. It counts as back only after at least 30 quiet minutes and three times its usual pace between firings. |
| Another problem joins it | `Also part of this: plexmediaserver.service failed`, once, when the problem is confirmed; problems confirmed together are one line. The card lists them: `Together with: …`. See [Signals and incidents](incidents.md#from-signal-to-incident). |
| An incident follows this one | `Also affected: Plex is down`, once, when the link is made; the card lists it: `Also affected: …`. The follower gets no card of its own. See [When one incident causes another](incidents.md#when-one-incident-causes-another). |
| A follower outlives its cause | On the follower's own card: `Still failing after its cause resolved: …`. It is its own incident again. |
| You unlink a follower | On its card: `Unlinked: this is its own problem again`. |
| The severity rises | `Escalated to critical: …`, naming the problem that raised it, and the card is updated. |
| It is still open | `Still ongoing (1d 2h): …` every 24 hours for warnings, every 4 hours for critical incidents. Settings: `[notify.renotify]`. |
| It resolves | `Resolved after 42m`, and the card shows it as resolved. |

## A new host's first ten minutes

A host that has just enrolled finds a burst of things that were already true: a full disk, swap in use, a service that was down. For the first ten minutes after its agent enrolled, its warning and info findings are held and go out together as one message, `<host> joined: N findings`, with the worst first and a link to each incident's page, where you can acknowledge or mute it. A critical finding is never held: it gets its own card at once, as always. A finding that becomes critical later also gets a card. After the ten minutes everything behaves as described below. If the summary cannot be delivered for another ten minutes, each finding gets its own card instead. Nothing is held when no notifier is configured to take the summary. A JSON webhook gets the summary as an extra copy, but it does not stand in for the cards: with a chat gateway configured, the findings still get their cards unless a notifier that can replace them took the summary.

A finding told only in that summary is not forgotten: if it is still open after the usual reminder interval (24 hours for a warning) it gets a card, and if it resolves first a card says so.

## Quiet hours

During `[notify.quiet_hours]` only critical alerts go out. Everything else is held, and when quiet hours end the held alerts go out as one message:

```text
While you were away: 2 alerts
- [warning] disk.free on /srv below 10%
- [info] backup.service failed (resolved)
```

Alerts still open also get their cards, so they have buttons and reminders. Alerts that resolved while held are listed as resolved instead of being posted, unless that message cannot be delivered, in which case they get cards too. An alert that escalates to critical during quiet hours goes out at once. Quiet hours use `[hub] timezone`, may span midnight, and follow daylight-saving changes.

## Delivery guarantees

Notifiers that take [incident events](../guide/notifiers.md#incident-events) are tracked on their own and do not follow this section's card rules: their events are dropped, not delayed, for incidents held by quiet hours, and resume after a restart from a marker kept per notifier.

Delivery is at least once. The hub records that a card was sent only after the chat platform confirmed it, so a card that could not be delivered is planned again the next time the incident changes, and a reminder or a held alert the next time that minute's tick runs. The same holds for the "while you were away" message: an alert stays held until its card or the summary reached you. A message that a platform accepted but the hub could not record is sent again, so a duplicate is possible after a crash. Discord deduplicates a retried message only if the hub sends a nonce, which it does not, so a duplicate card is possible after a crash.

## Not notified

Incidents in a maintenance window, or matched by a known condition (an ack rule), still change and are still stored, but nothing is posted about them.
