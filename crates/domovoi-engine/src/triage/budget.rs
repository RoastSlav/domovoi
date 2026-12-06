//! What one model run may spend: its output tokens, reserved before each request and settled
//! on what the model wrote, the room kept for the answer, and its deadline.

use std::sync::Arc;

use domovoi_core::ports::{AnswerSink, LlmError, LlmProvider, RunLimit, Usage, UsageSource};
use jiff::{SignedDuration, Timestamp};

use super::Shared;

/// How much a turn's output allowance grows when a model runs out of room before it
/// finishes. A reasoning model counts its reasoning against the allowance, so the
/// configured size can be too small for it to say anything at all.
const GROWN_OUTPUT_ALLOWANCE: u32 = 4;

/// The most one turn may ask a provider for. Configuration above this is clamped to it, so
/// the documented maximum holds on every path, the first request included.
pub const MAX_OUTPUT_ALLOWANCE: u32 = 16_000;

/// The allowance a retried turn asks for, or `None` when it is already at
/// [`MAX_OUTPUT_ALLOWANCE`].
pub(crate) fn grown_allowance(current: u32) -> Option<u32> {
    let next = current
        .saturating_mul(GROWN_OUTPUT_ALLOWANCE)
        .min(MAX_OUTPUT_ALLOWANCE);
    (next > current).then_some(next)
}

/// Every request one turn makes if it grows all the way to the ceiling: the first attempt
/// and each retry.
#[derive(Debug, Clone, Copy)]
struct Ladder {
    /// All requests of the sequence, first attempt included.
    total: u32,
    /// Only the retries, which are charged on top of a normal turn.
    retries: u32,
}

/// The growth ladder of one turn that keeps running out of room.
fn growth_ladder(per_turn: u32) -> Ladder {
    let mut ladder = Ladder {
        total: per_turn,
        retries: 0,
    };
    let mut current = per_turn;
    while let Some(next) = grown_allowance(current) {
        ladder.total = ladder.total.saturating_add(next);
        ladder.retries = ladder.retries.saturating_add(next);
        current = next;
    }
    ladder
}

/// The output tokens a run needs to do everything it may legitimately do: every normal turn
/// (`tool_calls + 1` requests), one turn's complete growth ladder, and the report repair
/// with its own complete ladder. This is the default `[triage] per_run.total_tokens`.
///
/// A ladder is counted as its first attempt plus each retry, so a complete 2,000 → 8,000 →
/// 16,000 sequence counts 26,000, not 16,000.
#[must_use]
pub fn default_total_output_tokens(per_turn: u32, tool_calls: u16) -> u32 {
    let per_turn = per_turn.min(MAX_OUTPUT_ALLOWANCE);
    let normal = per_turn.saturating_mul(u32::from(tool_calls).saturating_add(1));
    let ladder = growth_ladder(per_turn);
    normal
        .saturating_add(ladder.retries)
        .saturating_add(ladder.total)
}

/// What the successful model responses of one run reported, summed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct RunUsage {
    /// Input tokens over every response.
    pub(crate) input_tokens: u64,
    /// Output tokens over every response.
    pub(crate) output_tokens: u64,
    /// The summed price of the priced responses, or `None` when none was priced.
    pub(crate) cost_micros: Option<u64>,
    /// Whether some response had no known price, so the sum is not the whole cost.
    pub(crate) any_unpriced: bool,
}

impl RunUsage {
    /// Adds one response's usage.
    pub(crate) fn add(&mut self, usage: Usage) {
        self.input_tokens += u64::from(usage.input_tokens);
        self.output_tokens += u64::from(usage.output_tokens);
        match usage.cost_micros {
            Some(cost) => {
                self.cost_micros = Some(self.cost_micros.unwrap_or(0).saturating_add(cost));
            }
            None => self.any_unpriced = true,
        }
    }
}

/// Output tokens held for one request while it runs. It is the request's
/// `max_output_tokens`, and it ends either settled, spent or refunded.
#[derive(Debug)]
#[must_use = "a reservation must be settled, spent or refunded"]
pub(crate) struct Reservation {
    tokens: u32,
}

impl Reservation {
    /// The tokens held, which the request may ask the provider for.
    pub(crate) fn tokens(&self) -> u32 {
        self.tokens
    }
}

/// The output tokens one answer may need: a report turn that grows from `start` to the
/// ceiling, and one repair that does the same.
fn full_answer_reserve(start: u32) -> u32 {
    growth_ladder(start.min(MAX_OUTPUT_ALLOWANCE))
        .total
        .saturating_mul(2)
}

/// What bounds one model run: when it must be finished, and how many output tokens its
/// turns and the retries they need may have the model write.
///
/// Every request reserves its allowance here before it is sent, so no request can ask for
/// more than the run has left. When it is answered it is charged what the provider reported
/// it wrote, never more than it reserved; an answer without reported usage, or a failure, is
/// charged the whole reservation.
pub(crate) struct RunBudget {
    per_turn: u32,
    /// The run's output-token limit.
    total: u32,
    /// What answered and failed requests were charged.
    charged: u32,
    /// What the request in flight holds.
    reserved: u32,
    /// The answer reserve last weighed against the room to read.
    answer_reserve: u32,
    /// The limit that ended reading or the run, once one did.
    ending: Option<RunLimit>,
    deadline: Timestamp,
    /// The run's wall-clock limit in seconds, named in the failure when it passes.
    seconds: u32,
    usage: RunUsage,
    /// Told what each request writes, when the caller streams the answer.
    sink: Option<Arc<dyn AnswerSink>>,
}

impl std::fmt::Debug for RunBudget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunBudget")
            .field("per_turn", &self.per_turn)
            .field("total", &self.total)
            .field("charged", &self.charged)
            .field("reserved", &self.reserved)
            .field("deadline", &self.deadline)
            .field("usage", &self.usage)
            .field("streaming", &self.sink.is_some())
            .finish()
    }
}

impl RunBudget {
    /// The budget and deadline of a run served by `shared`. One triage run shares them
    /// across every provider it tries, so slow fallbacks do not extend the deadline.
    pub(crate) fn for_run(shared: &Shared) -> Self {
        let start = shared.deps.clock.now();
        let budget = &shared.settings.budget;
        let deadline = start
            .checked_add(SignedDuration::from_secs(i64::from(budget.max_seconds)))
            .unwrap_or(start);
        Self::new(
            budget.max_output_tokens,
            budget.max_total_output_tokens,
            deadline,
            budget.max_seconds,
        )
    }

    /// A budget of `total` output tokens, with turns that start at `per_turn`, ending at
    /// `deadline`, `seconds` after it began.
    fn new(per_turn: u32, total: u32, deadline: Timestamp, seconds: u32) -> Self {
        Self {
            per_turn: per_turn.min(MAX_OUTPUT_ALLOWANCE),
            total,
            charged: 0,
            reserved: 0,
            answer_reserve: 0,
            ending: None,
            deadline,
            seconds,
            usage: RunUsage::default(),
            sink: None,
        }
    }

    /// Streams what every request of this run writes to `sink`.
    pub(crate) fn with_sink(mut self, sink: Arc<dyn AnswerSink>) -> Self {
        self.sink = Some(sink);
        self
    }

    /// The sink the run streams to, if any.
    pub(crate) fn sink(&self) -> Option<&Arc<dyn AnswerSink>> {
        self.sink.as_ref()
    }

    /// What the run's successful responses used so far.
    pub(crate) fn usage(&self) -> RunUsage {
        self.usage
    }

    /// When the run must be finished.
    pub(crate) fn deadline(&self) -> Timestamp {
        self.deadline
    }

    /// The failure for a run whose time is gone, naming the limit that passed.
    pub(crate) fn deadline_error(&self) -> LlmError {
        deadline_error(self.seconds)
    }

    /// What a turn of `provider` starts with: the configured allowance, or what the model
    /// showed it needs, within [`MAX_OUTPUT_ALLOWANCE`].
    pub(crate) fn start(&self, shared: &Shared, provider: &dyn LlmProvider) -> u32 {
        shared
            .learned_output
            .start(provider, self.per_turn)
            .min(MAX_OUTPUT_ALLOWANCE)
    }

    /// The run's output-token limit.
    pub(crate) fn total(&self) -> u32 {
        self.total
    }

    /// The output tokens charged so far.
    pub(crate) fn charged(&self) -> u32 {
        self.charged
    }

    /// The output tokens neither charged nor held by a request in flight.
    pub(crate) fn remaining(&self) -> u32 {
        self.total
            .saturating_sub(self.charged)
            .saturating_sub(self.reserved)
    }

    /// The answer reserve last weighed against the room to read; 0 before any was.
    pub(crate) fn answer_reserve(&self) -> u32 {
        self.answer_reserve
    }

    /// The limit that ended reading or the run, if one did.
    pub(crate) fn ending(&self) -> Option<RunLimit> {
        self.ending
    }

    /// Holds `wanted` tokens for one request, or what is left when that is smaller. `None`
    /// when nothing is left, so the request is not sent.
    pub(crate) fn reserve(&mut self, wanted: u32) -> Option<Reservation> {
        let tokens = wanted.min(self.remaining());
        (tokens > 0).then(|| {
            self.reserved = self.reserved.saturating_add(tokens);
            Reservation { tokens }
        })
    }

    /// [`reserve`](Self::reserve), with the failure a run ends with when its output tokens
    /// are spent.
    pub(crate) fn reserve_or_fail(&mut self, wanted: u32) -> Result<Reservation, LlmError> {
        self.reserve(wanted).ok_or(LlmError::BudgetSpent {
            limit: RunLimit::OutputTokens,
            allowed: self.total,
        })
    }

    /// Ends `reservation` with a response that reported `usage`, and adds the usage to the
    /// run's totals. Reported output is charged, never more than was reserved; an estimate
    /// or no figure at all is charged the whole reservation, so the run is never
    /// under-counted. Returns what was charged.
    pub(crate) fn settle(&mut self, reservation: Reservation, usage: &Usage) -> u32 {
        self.usage.add(*usage);
        let held = reservation.tokens;
        let charge = match usage.source {
            UsageSource::Reported if usage.output_tokens > held => {
                tracing::warn!(
                    reported = usage.output_tokens,
                    reserved = held,
                    "a provider reported more output than the request allowed; charging the \
                     allowance",
                );
                held
            }
            UsageSource::Reported => usage.output_tokens,
            UsageSource::Estimated | UsageSource::Unknown => held,
        };
        self.release(held);
        self.charged = self.charged.saturating_add(charge);
        charge
    }

    /// Ends `reservation` with a request that failed: nobody knows what it generated, so it
    /// is charged in full.
    pub(crate) fn spend(&mut self, reservation: Reservation) {
        let held = reservation.tokens;
        self.release(held);
        self.charged = self.charged.saturating_add(held);
    }

    /// Ends `reservation` without a charge, for a request the provider refused outright, so
    /// a capability retry does not spend the run's budget twice.
    pub(crate) fn refund(&mut self, reservation: Reservation) {
        self.release(reservation.tokens);
    }

    fn release(&mut self, held: u32) {
        self.reserved = self.reserved.saturating_sub(held);
    }

    /// Whether another reading turn starting at `start` still fits beside the room kept for
    /// the answer. The reserve is one report turn and one repair, each grown from `start` to
    /// the ceiling; when the run's total cannot hold it, the reserve is the whole total and
    /// there is no room to read.
    pub(crate) fn room_to_read(&mut self, start: u32) -> bool {
        self.answer_reserve = full_answer_reserve(start).min(self.total);
        self.remaining() >= self.answer_reserve.saturating_add(start)
    }

    /// Records that `limit` ended reading, unless another limit already did.
    pub(crate) fn end_reading(&mut self, limit: RunLimit) {
        self.ending.get_or_insert(limit);
    }

    /// Records that `limit` ended the run without an answer.
    pub(crate) fn end_run(&mut self, limit: RunLimit) {
        self.ending = Some(limit);
    }
}

/// The failure a run ends with when its `seconds` of time are gone. It names the limit,
/// so a slow local model is not mistaken for a broken one.
pub(crate) fn deadline_error(seconds: u32) -> LlmError {
    LlmError::BudgetSpent {
        limit: RunLimit::Seconds,
        allowed: seconds,
    }
}

#[cfg(test)]
#[path = "budget_tests.rs"]
mod tests;
