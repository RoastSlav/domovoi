# Triage run budgets: honest accounting, a guaranteed answer, visible limits

Date: 2026-12-06. Status: approved design, ready for planning.

## Why

On 2026-12-06 the hub on `kuker` (v0.1.3, model `z-ai/glm-5.3-flash` via
`openai_compatible`) investigated four `disk.free` incidents on `tyron`. Two of the
investigations of `/mnt/parity` failed with "the run spent its whole output token budget
before the model finished", although the operation's own budgets were far from spent
(evidence 12/40 and 33/40). What the stored data shows:

- Each turn is charged its whole output allowance before it is sent, and nothing is given
  back. Turns wrote 1,000 to 4,000 tokens but were charged 8,000 or 16,000, because the
  model's turns had grown (2,000 → 8,000 → 16,000) and `allowance::Learned` makes later
  turns start at the grown size. The default total (82,000) was gone after 5 to 10 turns,
  before the 15 tool calls a run may make.
- Nothing stops reading in time to answer. `meta::loop_run::investigate` tells the model
  "Budget exhausted. Reply now" only when the tool-call budget is spent. When the token
  budget runs out the run fails and the evidence it gathered is lost.
- A spent token budget is `LlmError::Unavailable`, so `triage::run::failed` counts it as
  a model failure. After `DEGRADED_AFTER` of them the breaker opened: "the model has been
  unreachable since 16:12" notices, parked retries, probes, and repeated runs that read the
  same evidence again and hit the same limit.
- The limits that ended runs are not where the user looks. The deadline message names only
  the config key (`raise triage.per_run.seconds`); the token message names a label and
  section that do not exist ("Total tokens per run" under "Models and triage"; the page
  says "Output tokens per run" under Models → Triage and spending). The operation page's
  Budgets panel shows only the operation budgets, so a run that hit the 15-tool-call limit
  shows refused reads against a limit the page never mentions. The panel's time row reads
  "0 s / 72 h" for a 4-minute operation.

The maintainer wants a real fix, not a larger number: limits a person sets are hard caps and must
stay enforced, a run should end with an answer within them, a spent budget should be
reported as what it is, and every limit should be findable and visible.

## Goals

1. The output-token budget measures tokens the model actually wrote, and stays a hard cap.
2. An investigation that runs low on budget stops reading and answers inside its limits.
3. A spent run budget is a budget result: no outage notice, no breaker, no automatic retry.
4. Every message about a limit names the setting by its on-screen label and location, and
   in the web UI links to the field.
5. The operation page shows every limit that applies to the operation and to each model
   run in it, with what was used, and the time used is correct.
6. More sensible defaults: 8,000 output tokens per turn; the per-run total, when unset,
   calculated from the other settings as today (168,000 with defaults).

## Non-goals

- Changing the operation budgets (`[orchestration] budgets`) or their defaults.
- Changing tool-call, seconds or prompt-size defaults (15, 600 s, 128 KiB). The runs that
  failed were limited by neither.
- Resuming a failed run from its evidence. Rejected below.
- Changing how chat and follow-up questions (`converse_read`) end, beyond the shared
  accounting and the outage classification. They already return a partial answer.

## Anti-goals

- Any path on which a run can be charged, or can ask a provider for, more output than its
  limit allows. A limit that grows on its own is not a limit.
- Under-counting: when a provider does not report usage, the run is charged the whole grant.
- A setting that exists but can only be found from the config file reference.
- Rewriting history: a run's recorded limits are the ones that applied when it ran.

## Constraints

- AGENTS.md hard rules hold: no `unwrap`/`expect`/`panic!` in library code, no new
  `#[allow]`, hub layering (`cargo xtask arch-check`), secrets never in messages, one scope
  per PR title.
- The closed model tool set (ADR 0040) does not change.
- Stored data has to keep reading: operations and steps written by v0.1.3 have no per-run
  usage, and the UI must show them without the new rows rather than with wrong numbers.
- `api/openapi.json` and its fixtures change with the DTOs.

## Approaches considered

1. **Raise the total, or grow it with the learned allowance.** Rejected: a stopgap, and
   growing the total means the user's limit is not enforced.
2. **Keep failing, and have the next attempt resume from the evidence already read.**
   Rejected: it still fails first, and across attempts it spends more than the limit set
   for one run.
3. **Charge actual usage, keep room for the answer inside the limit, and report a spent
   budget as a budget result** (chosen), together with findable limits (part 4) and visible
   limits (part 5).

## Design

### Part 1: charge what was used

`triage::agent::RunBudget` becomes reserve-then-settle:

- Before a request: reserve `min(wanted, remaining)` and send exactly that as
  `max_output_tokens`. Nothing is sent when the reserve would be 0. This is today's
  `grant`, and it is what keeps the cap hard: a request can never ask for more than is left.
- After a response: settle. When `Usage.source` is `Reported`, charge
  `min(output_tokens, reserved)` and return the rest of the reservation. When it is
  `Estimated` or `Unknown`, charge the whole reservation. A provider that reports more than
  it was granted is charged the reservation (the cap cannot be exceeded by bookkeeping) and
  logged at `warn`.
- A response cut off at `StopReason::MaxTokens` is charged its reported output like any
  other; the growth retry then reserves again from what is left.
- `refund` for a capability rejection stays.
- `RunBudget` exposes what was charged, what is left and what was reserved for the answer
  (part 2), for parts 2 and 5.

`allowance::Learned` stays. With settle-on-actual, a larger starting allowance costs only
what the model uses, so it no longer drains the budget.

### Part 2: keep room for the answer

The investigation loop splits the run's total into reading and answering:

- **Answer reserve** = what one report turn may need: the per-turn start allowance for this
  provider (`Learned::start`) grown to its ceiling, plus the same for one report repair.
  That is the existing ladder arithmetic (`growth_ladder`), applied to the learned start.
  If the total is smaller than the reserve, the reserve is the whole total and the run goes
  straight to answering after the first turn.
- **Before each turn that offers tools**, the loop checks that what is left minus the answer
  reserve still covers that turn's start allowance. When it does not, the turn is sent with
  no tools and the `BUDGET_EXHAUSTED` message ("Budget exhausted. Reply now with the JSON
  report."), the same path the tool-call limit already uses (`state.told`).
- The answering turn and its repair spend from the reserve. If the model still cannot write
  a report within it, the run ends with a budget result (part 3).
- The order of checks per turn: deadline, then token room, then tool calls. Whichever limit
  ends reading is recorded as the run's ending limit (part 5).

`converse_read` gets the same token-room check, so chat answers instead of falling back to
`partial_answer` in the common case; `partial_answer` remains for the edge case.

### Part 3: a spent budget is a budget result

- Add `LlmError::BudgetSpent { limit: RunLimit }` (or an equivalent typed variant) in
  `domovoi_core::ports::llm`, where `RunLimit` names which per-run limit was spent: output
  tokens, seconds, or tool calls. It replaces the `Unavailable(TOKEN_BUDGET_SPENT)` string
  and `deadline_error`'s `Unavailable(...)`. `is_token_budget` goes away.
- `triage::run::failed` is not called for it: the breaker, the `TriageDegraded` event and
  the degraded advisory are for a model that does not answer. A spent budget is recorded on
  the run as its ending limit.
- The run's step fails with the budget message (part 4 wording) and the operation ends
  `failed` with that reason. It is not parked, not swept by `recover.rs`, and not retried
  automatically: the same run would hit the same limit. A person can run it again from the
  UI after changing the setting.
- The incident notification states the limit and links to the setting; it never says the
  model is unreachable.

Whether the run deadline (`seconds`) is a budget result or an outage: it is a budget result
when the run's own deadline passed; a single call hitting its provider timeouts
(`Silent for at most`, `One call at most`) stays a provider failure as today.

### Part 4: every limit is findable

- **One registry of limit settings** in the hub, for example
  `domovoi_config::limits::LIMIT_SETTINGS`: for each, the config key, the settings page
  group and section ids, and the on-screen label. It covers at least
  `triage.per_run.{tool_calls, seconds, output_tokens, total_tokens, prompt_bytes}`,
  `triage.{per_hour_runs, monthly_budget_usd}`, `orchestration.budgets.*`, and
  `llm.{primary,secondary}.{timeout, call_deadline}`.
- **Messages name settings through it.** A helper renders "raise **Seconds per run**
  (Settings → Models → Triage and spending)". Every limit message in the engine uses it:
  the token and deadline failures, "model turn budget spent", "evidence budget spent",
  "execution budget spent", "the {kind} budget is still spent; raise it to resume", the
  hourly and monthly refusals, and provider timeouts (which name `Silent for at most` or
  `One call at most` for the slot that timed out).
- **Messages carry the key.** Where a message reaches the API (step reasons, operation end
  reasons, advisories, notifications), it also carries the config key in a structured field
  (for example `setting: "triage.per_run.seconds"`), so the web UI renders the label as a
  link to `/settings#<key>` that opens the card and highlights the field
  (`useCardFromHash.ts` already opens cards from the hash). Discord and logs show the text.
- **The labels have one source.** The web settings groups (`groups.ts`, `groupsMore.ts`,
  `spec.ts`) and the registry must agree. A test fails when a registry key has no field on
  the settings page, when its label or location differs from the page, or when an engine
  message names a setting outside the registry. How the two sides share the data (generated
  TS from the registry, a hub endpoint, or a test that compares both) is left to the
  builder.
- **Nothing hides a limit.** The triage section shows its limits when triage is off, greyed
  with the existing off note, instead of removing them. `call_deadline` ("One call at most")
  shows for CLI providers too: it applies to every provider (`runtime/settings.rs` wraps
  each with `with_deadline`), so `providerShows` hiding it for `cli` is a bug.
- **Limit messages are never cut mid-sentence.** The stored notification subject of the
  2026-12-06 failure ends "…(triage.per_run.total_tokens)); it": the outage text wrapped the
  budget text and a length cut ended it mid-word. The new budget messages are short enough
  to fit every place they are stored or shown whole; where text still has to be shortened,
  the cut falls on a word boundary and ends with "…", and the full text stays available on
  the step.

### Part 5: the operation page shows every limit

- **Each reasoning-turn step records its run**: tool calls used, output tokens charged,
  seconds taken, the limits that applied (`tool_calls`, `total_tokens` after defaulting,
  `seconds`, `output_tokens` start allowance, answer reserve), and the ending limit if one
  ended reading or the run. This extends `StepUsage` (or sits beside it) and is stored with
  the step. Older steps have none of it.
- **The Budgets panel** (`web/src/pages/operations/OperationSide.tsx`) shows two groups:
  - **This investigation**: the existing rows, with the tokens row renamed to make clear it
    counts input and output ("Tokens read and written"). An unset limit reads "no limit
    set" and links to its setting, so it is not mistaken for the per-run cap. (On
    2026-12-06 the panel showed "Tokens 348,016 · no limit" beside a run that failed on its
    82,000 output-token cap.)
  - **Each model run**, for the latest run, with earlier runs on the turn's step in the
    graph and timeline: tool calls x / 15, output tokens x / 168,000, time x / 600 s, and
    which limit ended it if any.
  Every row links to its setting through the part-4 registry. A run without stored usage
  shows the group without numbers ("not recorded for runs before this version"), never
  zeros.
- **Time used is recorded when it changes meaning**: when a run ends and when the
  operation ends, `budgets.used.wall_seconds` is set to the elapsed time, not only in
  `decide::finish::tick`. Operations stored with 0 show the elapsed time from
  `started_at`/`ended_at` when those are present.

### Part 6: defaults

- `triage.per_run.output_tokens`: 2,000 → **8,000**. Every run on the incident model grew
  past 2,000 anyway, and with part 1 the larger start costs only what is used.
- `triage.per_run.total_tokens`, when unset: still `default_total_output_tokens`, still a
  hard cap: (15 + 1) × 8,000 + the 8,000 → 16,000 ladder = **168,000**. If part 2's reserve
  changes what the formula should count, the formula is updated to match and the new
  default stated in the docs; it stays derived from the other settings.
- Update every place that states the old numbers: `TriageLimits` doc comments, the
  configuration reference and LLM providers guide in `docs/book`, the settings help text,
  the hub's JSON schema output, and tests that assert 2,000 or 82,000.

## Tests that show it works

- Accounting: a run whose turns report less than their grant is charged what they report;
  an unreported response is charged its grant; a provider over-reporting cannot push the
  run past its total; property-style test that the sum of `max_output_tokens` sent minus
  refunds never exceeds the total.
- Answer reserve: a scripted provider that keeps calling tools ends with a report inside
  the total, through the no-tools "reply now" turn; a total smaller than the reserve still
  produces one answering turn; the 2026-12-06 shape (learned 8,000 start, 1–4k per turn,
  many tool calls) ends with a report.
- Classification: a spent budget does not increment the breaker, open the degraded
  advisory, emit `TriageDegraded`, park a retry or get swept by the recoverer.
- Registry: the web/hub agreement test; every engine limit message renders a registry
  label; the settings page shows triage limits with triage off and `call_deadline` for CLI.
- Panel: renders both groups, links each row, handles steps without stored usage, and shows
  real elapsed time.

## Settled during review

Answers from the code, and calls made for this design (marked "call").

- **Fallback chain** (call). The run budget stays one budget for the whole run, shared by
  the primary and every fallback, as `RunBudget::for_run` does today. The answer reserve is
  computed from whichever provider is attempting, from what is left. `BudgetSpent` ends the
  chain: a fallback would face the same cap, and trying it would only spend more of it.
- **Reserve arithmetic** (call). The reserve is recomputed before each turn from the
  attempting provider's current `Learned::start`: that start plus its ladder up to
  `MAX_OUTPUT_ALLOWANCE` (the report turn), plus the same ladder again (one repair). A
  learned growth mid-run moves the split between reading and answering inside the cap; it
  never moves the cap. When the total cannot hold the reserve, reading ends after the first
  turn and whatever is left is the reserve. `default_total_output_tokens` keeps its
  formula, which already counts the normal turns plus one ladder and the repair ladder, so
  the default stays 168,000.
- **What a budget result is** (from the code, plus a call). No new state, event or
  notification kind. The reasoning turn step fails, the operation ends `failed` with its
  `end_reason` (column from migration 0004), and the existing incident-channel
  notification step carries the budget message. The incident stays open without a report,
  as with any failed investigation today. A person runs it again with the existing manual
  start (`manual` in `investigate/start.rs`). Only the classification (not
  `triage::run::failed`, not parked, not swept) is new.
- **Tool calls** (call). `RunLimit::ToolCalls` is only ever recorded as a run's ending
  limit; reaching it keeps today's graceful "reply now" path and never produces
  `BudgetSpent`. `BudgetSpent` comes from output tokens (including a report or repair that
  does not fit the reserve) and from the run deadline.
- **Usage source** (from the code). `openai_compatible` streams with
  `stream_options.include_usage` and reports `UsageSource::Reported` when the final usage
  chunk arrives; a provider that refuses `include_usage` is retried without it and its usage
  is `Estimated` or `Unknown` (`domovoi-llm/src/usage.rs`). `output_tokens` is what the
  provider reports as generated, reasoning included when the provider counts it there.
  Estimated and Unknown keep the whole-grant charge (anti-goal: no under-counting).
- **Where the run record lives** (from the code, plus a call). `StepUsage` is not stored on
  the step today; the writer folds it into the operation's budgets. The per-run record is
  new stored data: a new numbered migration (0006 or next free) next to the baseline, per
  ADR 0039. Never edit `0001_init.sql`. A nullable JSON column on `steps` for reasoning
  turns is the suggested shape; the builder may choose a table instead. With several
  providers in one turn, the record covers the turn as a whole (one run), and names the
  provider that answered or failed last.
- **Which label wins** (call). The settings page's labels and locations win: they are what
  a person sees. The registry copies them (group id and section id as in `groups.ts` and
  `groupsMore.ts`, plus the label), and messages are rendered from the registry. The
  "Seconds per run" example in Part 4 is today's page label. The token messages change to
  the page's "Output tokens per run".
- **Time used** (call). `budgets.used.wall_seconds` is the operation's elapsed time since
  `started_at`, written whenever a run ends and when the operation ends, so it is cumulative
  for the operation. The per-run row shows that run's own seconds against
  `triage.per_run.seconds`. The two rows are labelled "This investigation" and "This run",
  so different numbers are expected.

## Left to the builder

- Exact type and field names (`RunLimit`, the stored run record, DTO fields) and the
  migration shape for the new step data, within the single-baseline migration rules
  (ADR 0039).
- How the limit registry reaches the web UI.
- Whether this lands as one PR or several (one scope per PR title); a natural split is
  engine accounting and classification, settings registry and messages, operation page,
  defaults and docs.
- Whether the accounting change deserves an ADR (recommended: it changes what the
  documented "charged before it is sent" guarantee means).
- CHANGELOG entries.
