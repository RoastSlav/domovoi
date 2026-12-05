# 0054. Approved relations link incidents without a model

- Status: Accepted
- Date: 2026-12-05

## Context

Burst grouping makes problems that start together on one host one incident. It cannot see cause between incidents that start apart, or that bursts must keep apart (a security check keeps its own incident). On 2026-12-05 an unattended NVIDIA driver upgrade failed `nvidia-cdi-refresh.service` on tyron, and Plex failed because of it, an hour apart: two cards, two threads, two triage runs and reminders for both, for one problem.

What the code gives us:

- The knowledge graph already holds relations (`depends_on`, `runs_on`, `stores_on`) between hosts, containers, units and named things, with a source (`user`, `inferred`, …) and a status. Only the owner writes them, through the API, and nothing reads them while handling incidents.
- Triage already runs once per incident, capped at 30 runs an hour, and is most likely to be capped during an outage, when cause matters most.
- The incident manager decides every change in a pure `decide`, and the notify planner sees one incident's state at a time.

## Decision

1. **A link is a field on the downstream incident**, `parent_link` (the cause, how it was made, when the cause went away), stored in the incident's JSON body. No table and no migration. An incident follows at most one other, never itself, never in a cycle, and a security incident never follows anything.
2. **Only the owner's relations link incidents deterministically.** After every decision, and on every tick, the manager matches each active incident's subjects (its unit or container target and those of its members) against the other active incidents on the same host through live and stale relations whose source is `user`, in both directions. Inferred relations never link. The relations are read into the manager's state with the rest; the hub refreshes `observed_at` on a relation each time it links two incidents, so a useful relation never reads as stale.
3. **Triage proposes, the owner decides.** The triage context lists up to ten other open incidents on the host by the last 8 characters of their id. The report may carry one `link` (caused by or causing, why, an optional relation). The manager checks it against the incidents and subjects that exist; an unchecked relation is dropped and the link proposed without it; a relation the owner already holds or turned down is not proposed. The proposed relation is stored as `inferred`. Confirming makes it the owner's (the inferred one is retracted and a `user` relation recorded); turning it down retracts it, and a retracted relation blocks the same proposal later. No extra model call is made.
4. **A follower is quiet, and speaks up when the link may be wrong.** It gets no card of its own if it had none, no reminders, folds or escalation lines, and no triage when it was linked before triage ran. The cause's thread says `Also affected` once. When the cause resolves and the follower still fails after a five-minute grace, the link ends and the follower speaks up on its own card. Unlinking resumes everything and triages it if it was never triaged. A pair that was unlinked is not linked again in the follower's episode.
5. **Links stay on one host** for now. The data model does not rule cross-host links out.

## Consequences

- One outage is one card and one triage run once the owner has confirmed how the pieces depend on each other, without spending model budget.
- A wrong confirmed relation could hide a real problem behind its cause. The guards are: nothing goes quiet on a proposal, security incidents never follow, a follower that outlives its cause speaks up, and **Not related** is always on the follower's card.
- The triage prompt grows by a bounded list of at most ten lines.
- The owner's knowledge graph fills from real incidents, one confirmed relation at a time.
