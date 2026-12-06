use domovoi_core::ports::{LlmError, RunLimit, Usage, UsageSource};
use domovoi_testkit::build::T0;
use proptest::prelude::*;

use super::{RunBudget, RunUsage, full_answer_reserve};

fn budget(per_turn: u32, total: u32) -> RunBudget {
    RunBudget::new(per_turn, total, T0, 600)
}

fn usage(input: u32, output: u32, cost: Option<u64>) -> Usage {
    Usage {
        input_tokens: input,
        output_tokens: output,
        cost_micros: cost,
        source: UsageSource::Reported,
        cost_source: None,
        cache_read_tokens: 0,
        cache_write_tokens: 0,
    }
}

fn written(output: u32, source: UsageSource) -> Usage {
    Usage {
        source,
        ..usage(0, output, Some(0))
    }
}

#[test]
fn run_usage_sums_every_call_and_marks_an_unpriced_one() {
    let mut total = RunUsage::default();
    total.add(usage(100, 10, Some(5)));
    total.add(usage(50, 20, Some(7)));
    assert_eq!(
        (total.input_tokens, total.output_tokens, total.cost_micros),
        (150, 30, Some(12))
    );
    assert!(!total.any_unpriced);
    total.add(usage(1, 1, None));
    assert!(total.any_unpriced);
    assert_eq!(total.input_tokens, 151);
}

#[test]
fn run_is_charged_reported_output_not_its_grant() {
    let mut run = budget(8000, 20_000);
    let held = run.reserve(8000).expect("room");
    assert_eq!(held.tokens(), 8000);
    assert_eq!(
        run.remaining(),
        12_000,
        "the reservation is held while it runs"
    );
    assert_eq!(
        run.settle(held, &written(1500, UsageSource::Reported)),
        1500
    );
    assert_eq!(run.charged(), 1500);
    assert_eq!(run.remaining(), 18_500, "the unused part comes back");
}

#[test]
fn unreported_usage_is_charged_the_whole_grant() {
    for source in [UsageSource::Estimated, UsageSource::Unknown] {
        let mut run = budget(2000, 10_000);
        let held = run.reserve(2000).expect("room");
        assert_eq!(run.settle(held, &written(10, source)), 2000, "{source:?}");
        assert_eq!(run.remaining(), 8000);
    }
    let mut run = budget(2000, 10_000);
    let held = run.reserve(2000).expect("room");
    run.spend(held);
    assert_eq!(run.remaining(), 8000, "a failed request is charged in full");
}

#[test]
fn over_reported_usage_never_passes_the_total() {
    let mut run = budget(4000, 6000);
    let held = run.reserve(4000).expect("room");
    assert_eq!(
        run.settle(held, &written(50_000, UsageSource::Reported)),
        4000
    );
    let held = run.reserve(4000).expect("what is left");
    assert_eq!(held.tokens(), 2000, "clipped to what is left");
    run.settle(held, &written(u32::MAX, UsageSource::Reported));
    assert_eq!(run.charged(), 6000, "never more than the total");
    assert_eq!(run.remaining(), 0);
    assert_eq!(
        run.reserve_or_fail(1).err(),
        Some(LlmError::BudgetSpent {
            limit: RunLimit::OutputTokens,
            allowed: 6000
        })
    );
}

#[test]
fn capability_retry_does_not_charge_twice() {
    let mut run = budget(2000, 5000);
    let refused = run.reserve(2000).expect("room");
    run.refund(refused);
    assert_eq!(run.remaining(), 5000);
    let retried = run.reserve(2000).expect("room");
    run.settle(retried, &written(2000, UsageSource::Reported));
    assert_eq!(run.charged(), 2000, "only the request that ran is charged");
}

#[test]
fn learned_growth_mid_run_moves_reading_room_not_the_cap() {
    // 2,000 -> 8,000 -> 16,000 twice is 52,000; 8,000 -> 16,000 twice is 48,000.
    assert_eq!(full_answer_reserve(2000), 52_000);
    assert_eq!(full_answer_reserve(8000), 48_000);
    let mut run = budget(2000, 82_000);
    let held = run.reserve(27_000).expect("room");
    run.settle(held, &written(27_000, UsageSource::Reported));
    // 55,000 left: reading at 2,000 needs 54,000, reading at 8,000 needs 56,000.
    assert!(run.room_to_read(2000));
    assert_eq!(run.answer_reserve(), 52_000);
    assert!(
        !run.room_to_read(8000),
        "a larger learned start ends reading sooner"
    );
    assert_eq!(run.answer_reserve(), 48_000);
    assert_eq!(run.total(), 82_000, "the cap does not move");
    let held = run.reserve(16_000).expect("the answer fits");
    assert_eq!(held.tokens(), 16_000);
    run.spend(held);
}

#[test]
fn a_total_below_the_reserve_leaves_no_room_to_read() {
    let mut run = budget(2000, 10_000);
    assert!(!run.room_to_read(2000));
    assert_eq!(
        run.answer_reserve(),
        10_000,
        "the whole total is the reserve"
    );
}

#[test]
fn the_first_limit_that_ends_reading_is_kept_and_a_spent_run_overrides_it() {
    let mut run = budget(2000, 10_000);
    run.end_reading(RunLimit::ToolCalls);
    run.end_reading(RunLimit::OutputTokens);
    assert_eq!(run.ending(), Some(RunLimit::ToolCalls));
    run.end_run(RunLimit::Seconds);
    assert_eq!(run.ending(), Some(RunLimit::Seconds));
}

/// What one scripted request does with its reservation.
#[derive(Debug, Clone)]
enum Outcome {
    Reported(u32),
    Unreported,
    Failed,
    Refused,
}

fn outcome() -> impl Strategy<Value = Outcome> {
    prop_oneof![
        (0u32..40_000).prop_map(Outcome::Reported),
        Just(Outcome::Unreported),
        Just(Outcome::Failed),
        Just(Outcome::Refused),
    ]
}

proptest! {
    #[test]
    fn requests_never_ask_for_more_than_is_left(
        total in 0u32..200_000,
        turns in proptest::collection::vec((1u32..20_000, outcome()), 0..60),
    ) {
        let mut run = budget(2000, total);
        let mut asked: u64 = 0;
        let mut refunded: u64 = 0;
        for (wanted, outcome) in turns {
            let left = run.remaining();
            let Some(held) = run.reserve(wanted) else {
                prop_assert_eq!(left, 0, "a request is refused only when nothing is left");
                continue;
            };
            prop_assert!(held.tokens() <= left && held.tokens() <= wanted);
            asked += u64::from(held.tokens());
            match outcome {
                Outcome::Reported(n) => {
                    run.settle(held, &written(n, UsageSource::Reported));
                }
                Outcome::Unreported => {
                    run.settle(held, &written(0, UsageSource::Unknown));
                }
                Outcome::Failed => run.spend(held),
                Outcome::Refused => {
                    refunded += u64::from(held.tokens());
                    run.refund(held);
                }
            }
            prop_assert!(run.charged() <= total);
            prop_assert!(asked - refunded >= u64::from(run.charged()));
        }
        prop_assert!(u64::from(run.charged()) <= u64::from(total));
    }
}
