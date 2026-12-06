# Plan: triage run budgets and visible limits

Design: [`../specs/2026-12-06-triage-run-budget-design.md`](../specs/2026-12-06-triage-run-budget-design.md).
Branch base: `triage-run-budget`. Six pull requests, in this order; each has one scope in its
title, its own branch from `main` (after the previous one merges), and only the scoped checks
from AGENTS.md step 4.

Order and why: PR 1 stops investigations failing and is the one that matters most on its own.
PR 2 is the small defaults change, safe only after PR 1 charges actual use. PRs 3 and 4 make
limits findable (engine, then web). PRs 5 and 6 make them visible (stored data, then web).

---

## PR 1 — `fix(engine): end a triage run with an answer inside its token budget`

Design parts 1, 2, 3.

### Files

- `crates/domovoi-core/src/ports/llm.rs`: add `RunLimit { OutputTokens, Seconds, ToolCalls }`
  and `LlmError::BudgetSpent { limit: RunLimit }` (doc comments; `RunLimit::ToolCalls` is
  documented as an ending-limit record only).
- `crates/domovoi-engine/src/triage/budget.rs` (new): `RunBudget` moved out of `agent.rs`
  (which is at 426 lines and would pass 500), with reserve-then-settle:
  `reserve(wanted) -> Option<Reservation>`, `settle(Reservation, &Usage)`,
  `refund(Reservation)`, `remaining()`, `answer_reserve(start)`,
  `room_to_read(start) -> bool`, and the charged/limit/ending-limit figures part 5 stores.
  The ladder helpers (`grown_allowance`, `growth_ladder`, `default_total_output_tokens`)
  move with it.
- `crates/domovoi-engine/src/triage/agent.rs`: `ask` reserves, sends the reservation as
  `max_output_tokens`, settles on every response (MaxTokens included), refunds on
  `CapabilityRejected`; spent → `LlmError::BudgetSpent { OutputTokens }`. `deadline_error`
  returns `BudgetSpent { Seconds }`. Remove `TOKEN_BUDGET_SPENT` and `is_token_budget`.
- `crates/domovoi-engine/src/triage/meta/loop_run.rs`: before each turn in `investigate`
  and `converse_read`, check deadline, then `room_to_read(Learned::start(provider))`, then
  tool calls; no room → set `state.told`, send the turn with no tools and
  `BUDGET_EXHAUSTED`; record which limit ended reading. `converse_read` matches
  `BudgetSpent { OutputTokens }` where it matched `is_token_budget`.
- `crates/domovoi-engine/src/triage/run.rs` (500 lines: split first, e.g. move
  `refusal_text` and the breaker bookkeeping into `run/breaker.rs`): the fallback chain
  stops on `BudgetSpent`.
- `crates/domovoi-engine/src/operations/investigate/call_model.rs`: on `BudgetSpent` do not
  call `triage::run::failed`; end the turn failed and the operation `failed` with the budget
  `end_reason`; no parking. Check `recover.rs`'s sweep selects only failures caused by an
  outage (filter on the recorded cause), so it never restarts a budget failure.
- Exhaustive `match` arms on `LlmError` elsewhere (`grep -rn "LlmError::" crates`), in
  `domovoi-llm`, `domovoi-hub` and `domovoi-chat`: handle the new variant (it never comes
  from a provider; map it as "not a provider failure").

### Tests (engine unless noted; fakes from `domovoi-testkit`)

- `run_is_charged_reported_output_not_its_grant`
- `unreported_usage_is_charged_the_whole_grant`
- `over_reported_usage_never_passes_the_total`
- `requests_never_ask_for_more_than_is_left` (property-style over random turn sizes)
- `capability_retry_does_not_charge_twice`
- `investigation_that_keeps_calling_tools_answers_within_the_total`
- `total_smaller_than_the_reserve_still_gets_one_answering_turn`
- `learned_growth_mid_run_moves_reading_room_not_the_cap`
- `run_shaped_like_the_2026_12_06_failure_ends_with_a_report` (learned 8,000 start,
  1–4k per turn, model calling tools every turn, default total)
- `report_that_does_not_fit_the_reserve_ends_as_budget_spent`
- `budget_spent_stops_the_fallback_chain`
- `budget_spent_does_not_open_the_breaker_or_degraded_notice`
- `budget_spent_investigation_is_not_parked_or_recovered`
- `run_deadline_is_budget_spent_but_a_call_timeout_is_a_provider_failure`
- `tool_call_limit_still_asks_for_the_answer`

### Checks

`cargo fmt --all`; clippy and nextest for `domovoi-core`, `domovoi-engine`, `domovoi-llm`,
`domovoi-hub`, `domovoi-chat`; `cargo nextest run -E 'rdeps(domovoi-core)'` (public enum
changed); `cargo xtask arch-check` (new modules).

---

## PR 2 — `feat(config): raise the default output allowance per triage turn to 8000`

Design part 6.

### Files

- `crates/domovoi-config/src/hub/llm.rs`: `default_output_tokens` → 8,000; doc comments of
  `output_tokens` and `total_tokens` (new numbers, and "charged what the model writes").
- `docs/book/src/guide/llm-providers.md`: the 2,000 / 82,000 paragraph and the "charged
  before it is sent" sentence.
- `cargo xtask docs-config` to regenerate `docs/book/src/reference/configuration.md`.
- `web/src/pages/settings/groups.ts`: help text for both token fields (the only `web/` line;
  allowed in the same PR as a text change, or moved to PR 4 if CI's scope check objects).
- Tests asserting 2,000 or 82,000 (`grep -rn "82_000\|82000\|2000" crates/*/src
  crates/*/tests | grep -i token`), updated; hub `runtime/settings.rs` budget tests.

### Tests

- `default_total_output_tokens_is_168000_with_defaults`
- `configured_total_tokens_is_never_raised_by_defaults`

### Checks

clippy and nextest for `domovoi-config`, `domovoi-hub`; `cargo xtask docs-config`;
`cargo xtask docs-links`.

---

## PR 3 — `feat(engine): name every limit by its setting`

Design part 4, server side.

### Files

- `crates/domovoi-core/src/limits.rs` (new; the engine may only depend on core):
  `LimitSetting { key, group, section, label }` and `LIMIT_SETTINGS`, copying today's page
  labels and locations from `groups.ts`, `groupsMore.ts` and `spec.ts`; `render(key)` →
  "raise **{label}** (Settings → {group title} → {section title})". Covers the keys listed in
  design part 4.
- Engine messages switched to it: `triage/budget.rs` (token and deadline), `operations/decide/
  steps.rs` (model turn, evidence), `operations/decide/execution.rs` (execution),
  `operations/decide/mod.rs` ("still spent; raise it to resume"), `triage/run.rs` and
  `operations/investigate/queue.rs` (hourly, monthly). Provider timeouts: `domovoi-llm`
  stays wording-free; the engine adds the setting when it records `Timeout` (slot known
  there).
- Structured key: step `reason`, operation `end_reason`, advisories and notification
  payloads gain an optional `setting` (config key). Storage: steps and operations keep the
  text in their existing columns and the key in a new nullable column each (new migration,
  next free number). DTOs in `crates/domovoi-hub/src/api/` (`dto_trace.rs` and the
  operation/step/advisory DTOs) gain `setting: Option<String>`. `cargo xtask openapi`.
- `crates/domovoi-engine/src/operations/investigate/plumbing.rs`: `cut` ends on a word
  boundary with "…"; `short` keeps 280. Same change to the other `cut` helpers that shorten
  user-facing reasons (`triage/tools.rs`, `conversations/mod.rs`) only where a reason is cut.
- Registry fixture: a Rust test in `domovoi-hub` that writes
  `api/fixtures/limit_settings.json` from `LIMIT_SETTINGS` (the fixture rule: rewritten only
  by the test that owns it).

### Tests

- `every_limit_message_names_a_registered_setting` (scan of the rendered messages)
- `token_budget_message_names_output_tokens_per_run_on_the_triage_card`
- `deadline_message_names_seconds_per_run_on_the_triage_card`
- `provider_timeout_names_the_slot_setting_that_ended_it`
- `step_reason_and_end_reason_carry_the_setting_key`
- `cut_reason_ends_on_a_word_with_an_ellipsis`
- `limit_settings_fixture_matches_the_registry` (owns the fixture)

### Checks

clippy and nextest for `domovoi-core`, `domovoi-engine`, `domovoi-store`, `domovoi-hub`,
`domovoi-llm`; `rdeps(domovoi-core)`; `cargo xtask arch-check`; `cargo xtask openapi`.

---

## PR 4 — `feat(web): link every limit message to its setting and never hide one`

Design part 4, web side.

### Files

- `cd web && npm run gen:api` after PR 3's openapi.
- A `SettingLink` component (`web/src/components/` or the operations folder, per
  `web/DESIGN.md`): label from the settings groups, href `/settings#<key>`.
- `web/src/pages/settings/useCardFromHash.ts`: a hash naming a field key opens its card and
  highlights the field (motion per DESIGN.md).
- Where reasons render (operation step detail, operation header "Why it ended", incident
  notices, advisories in `HealthStrip.tsx`): render `setting` as `SettingLink`.
- `web/src/pages/settings/groups.ts` / `Section.tsx`: triage limits stay visible when triage
  is off, greyed with the off note.
- `web/src/pages/settings/spec.ts` `providerShows`: show `call_deadline` for `cli`.

### Tests (vitest)

- `every registered limit setting is a field on the settings page with the same label and card`
  (reads `api/fixtures/limit_settings.json`)
- `a step reason with a setting links to that field`
- `opening /settings#triage.per_run.seconds opens the triage card and highlights the field`
- `triage limits stay visible while triage is off`
- `one call at most shows for a CLI provider`

### Checks

From `web/`: the vitest files above, `npm run lint`, `npm run typecheck`,
`npm run format:check`.

---

## PR 5 — `feat(engine): record what each model run used and the limits that applied`

Design part 5, server side.

### Files

- `crates/domovoi-core/src/operation/step.rs`: `RunRecord { tool_calls_used,
  output_tokens_charged, seconds, limits: RunLimits { tool_calls, total_tokens, seconds,
  output_tokens_start, answer_reserve }, ended_by: Option<RunLimit>, provider }`.
- `crates/domovoi-engine/src/operations/investigate/call_model.rs` and
  `operations/decide/turn.rs` (`Ending`): carry the record from `RunBudget`/loop state to the
  step.
- New migration (next free number): nullable `run` JSON column on `steps`. Store crate
  read/write; old rows read as `None`.
- `crates/domovoi-engine/src/operations/decide/`: set `budgets.used.wall_seconds` to elapsed
  since `started_at` when a turn ends and when the operation ends (shared helper with
  `finish::tick`).
- `crates/domovoi-hub/src/api/dto_trace.rs`: `RunRecordDto` on reasoning-turn steps, and the
  latest run on the operation DTO; `cargo xtask openapi`; wire fixtures regenerated by their
  owning tests.

### Tests

- `reasoning_turn_stores_its_run_usage_and_limits`
- `changing_settings_later_does_not_change_a_stored_run`
- `run_ended_by_token_room_records_output_tokens_as_its_ending_limit`
- `steps_written_before_this_version_read_without_a_run_record`
- `wall_seconds_is_elapsed_time_after_a_normal_investigation`
- Snapshot of the operation DTO with a run record (`cargo insta review`).

### Checks

clippy and nextest for `domovoi-core`, `domovoi-engine`, `domovoi-store`, `domovoi-hub`;
`rdeps(domovoi-core)`; `cargo xtask arch-check`; `cargo xtask openapi`.

---

## PR 6 — `feat(web): show every limit of an investigation and of each model run`

Design part 5, web side.

### Files

- `npm run gen:api`.
- `web/src/pages/operations/OperationSide.tsx` (`BudgetsPanel`): two groups, "This
  investigation" and "This run"; tokens row renamed "Tokens read and written"; unset limit
  reads "no limit set" with a `SettingLink`; each row links to its setting; run rows from
  the latest run record, with "ended this run" on the limit that ended it; "not recorded for
  runs before this version" when there is no record; time from the corrected
  `wall_seconds`, falling back to `started_at`/`ended_at` when it is 0.
- Step detail (graph and timeline drawer): the same run rows for that turn.
- `web/src/pages/operations/tone.ts`: words for the new rows.

### Tests (vitest)

- `budgets panel shows the investigation and the latest run`
- `the limit that ended a run is marked`
- `an unset limit says no limit set and links to its setting`
- `a run without a stored record says so instead of showing zeros`
- `time used falls back to elapsed time for older operations`

### Checks

From `web/`: those vitest files, `npm run lint`, `npm run typecheck`, `npm run format:check`.

---

## After all six

- CHANGELOG entries (each PR adds its own under the unreleased section).
- ADR `docs/adr/0044-charge-triage-runs-for-what-they-write.md` with PR 1: the run budget
  reserves before a request and settles to reported use; unknown use is charged in full; a
  room for the answer is kept inside the cap; a spent budget is not an outage.
- Deploy to `kuker` and rerun the `/mnt/parity` investigation by hand to confirm it ends with
  a report and the panel shows both groups.
