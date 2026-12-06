# 0056. Charge triage runs for what they write

- Status: Accepted
- Date: 2026-12-06

## Context

A triage run has a total output-token budget, `triage.per_run.total_tokens`. Until now every model request was charged its whole output allowance before it was sent, and nothing came back when the model wrote less. Once a model had to grow a turn (2,000 → 8,000 → 16,000), later turns of that model started at the grown allowance, so each turn cost 8,000 or 16,000 while the model wrote 1,000 to 4,000. On 2026-12-06 two investigations failed this way with most of their tool calls unused, and the evidence they had read was lost.

Two more things made it worse:

- Reading never stopped in time to answer. The model was told "Budget exhausted. Reply now" only when its tool calls ran out; when the tokens ran out first the run failed.
- A spent budget was reported as `LlmError::Unavailable`, so it counted toward the outage breaker: after three such runs the hub said the model was unreachable, parked retries and restarted the same runs, which hit the same limit again.

## Decision

1. **Reserve, then settle.** Before a request the run reserves `min(wanted, left)` and sends exactly that as `max_output_tokens`; nothing is sent when the reserve would be 0, so a request never asks for more than the run has left. When the response arrives the run is charged what the provider reported it wrote (`UsageSource::Reported`), never more than it reserved, and the rest is returned. An estimate or no figure is charged the whole reservation, and so is a failed request. A refused capability is refunded, as before. The total stays a hard cap.
2. **Keep room for the answer.** The answer reserve is one report turn grown from the provider's current start allowance to the 16,000 ceiling, plus one repair grown the same way. Before each further reading turn the investigation checks that what is left, minus the reserve, still covers that turn's start; when it does not, the model is told to answer now, by the path the tool-call limit already used. The order is deadline, then token room, then tool calls. When the total cannot hold the reserve, reading ends after the first turn. Chat uses the same check.
3. **A spent run budget is a budget result.** `LlmError::BudgetSpent { limit: RunLimit, allowed }` names the limit (output tokens or the run's seconds) and replaces the `Unavailable` text. It does not count toward the outage breaker, open the degraded notice or emit `TriageDegraded`. It ends the provider chain, since a fallback shares the budget. The turn fails with the budget message, the operation ends failed with that reason, no retry is scheduled and the recoverer does not restart it. A person runs it again after changing the setting. A provider's own timeout (`LlmError::Timeout`) stays a provider failure.

The learned start allowance stays: with settle-on-actual a larger start costs only what the model writes.

## Consequences

- The documented "every request is charged before it is sent" now means reserved before it is sent and settled on what was written.
- A provider that does not report usage is charged as before, so a run is never under-counted.
- A total smaller than the answer reserve leaves one reading turn. With the defaults the reserve is 52,000 of 82,000 at a 2,000 start.
- The stored turn output gains a `budget_spent` flag, which the retry and the recoverer read. Turns stored before it read as not spent.
- Tests in `domovoi-engine` cover the accounting, the reserve and the classification; `ScriptedLlm::push_cut_off` lets a test model a turn that writes its whole allowance.

## Alternatives considered

- Raise the total, or grow it with the learned allowance: a stopgap, and a limit that grows on its own is not a limit.
- Keep failing and resume the next attempt from the evidence already read: it still fails first, and across attempts spends more than one run's limit.
