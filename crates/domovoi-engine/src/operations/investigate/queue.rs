//! Investigations that wait for a model run take the free runs in the order they started.
//!
//! When the hourly run limit is reached, every waiting investigation parks a `build_context`
//! retry marked `slot`. Its place in line is the number of such waiters older than it
//! (operation ids are UUIDv7, so their order is the order the operations started). The n-th
//! waiter's run frees when the n-th start in the window leaves the hour, so waiters wake one at
//! a time instead of all at once, and a waiter that wakes early goes back to sleep without a
//! new step.

use domovoi_core::OperationId;
use domovoi_core::ports::{AggregateKind, EffectKind, EffectRecord, StoreError};
use jiff::Timestamp;

use crate::operations::writer::OpShared;
use crate::triage::Shared;
use crate::triage::admission::{ADMISSION_RETRY, hour_ago, slot_after};

/// The most waiting retries one place in line is counted against.
const WAITERS_READ: u16 = 500;

/// Where a waiting investigation stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// A run is free for it now.
    Now,
    /// It waits: `ahead` investigations go first, and its run frees at `at`.
    Wait { at: Timestamp, ahead: usize },
}

/// Whether an effect is a retry parked for a model run.
pub(super) fn is_slot_wait(effect: &EffectRecord) -> bool {
    effect.kind == EffectKind::BuildContext.as_str()
        && effect.payload["retry"] == true
        && effect.payload["slot"] == true
}

/// The place of the waiter `ahead` in line, given the starts in the window (oldest first) and
/// the hourly `capacity`. Pure, so the arithmetic is tested without a store.
pub(super) fn place_in(
    starts: &[Timestamp],
    capacity: usize,
    ahead: usize,
    now: Timestamp,
) -> Place {
    // The run that frees this waiter's slot is the start at `index`; below zero a run is free.
    let Some(index) = (ahead + starts.len()).checked_sub(capacity) else {
        return Place::Now;
    };
    // More waiters than starts in the window: their runs free after runs that have not started
    // yet, so the waiter checks again when the newest known run leaves the hour.
    let at = starts
        .get(index)
        .or(starts.last())
        .and_then(|start| slot_after(*start))
        .or_else(|| now.checked_add(ADMISSION_RETRY).ok())
        .unwrap_or(now);
    Place::Wait { at, ahead }
}

/// The place of `operation` in the line for model runs.
pub(super) async fn place(
    shared: &OpShared,
    triage: &Shared,
    operation: OperationId,
) -> Result<Place, StoreError> {
    let now = triage.deps.clock.now();
    let starts = triage.deps.admission.starts_since(hour_ago(now)).await?;
    let mine = operation.to_string();
    let ahead = shared
        .deps
        .effect_read
        .pending_of(
            EffectKind::BuildContext,
            AggregateKind::Operation,
            WAITERS_READ,
        )
        .await?
        .iter()
        .filter(|effect| is_slot_wait(effect) && effect.aggregate.id < mine)
        .map(|effect| effect.aggregate.id.as_str())
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let capacity = triage.settings.per_hour_runs as usize;
    Ok(place_in(&starts, capacity, ahead, now))
}

/// The sentence a turn shows when it waits in line: the limit, how many go first, and when it
/// tries again. It keeps the words "tries again", which tell the notice not to repeat the time.
pub(super) fn wait_text(triage: &Shared, ahead: usize, at: Timestamp) -> String {
    let when = domovoi_core::clock_text::clock_in(at, &triage.deps.zone);
    let runs = triage.settings.per_hour_runs;
    match ahead {
        0 => format!(
            "the limit of {runs} triage runs per hour is reached; it tries again from {when}"
        ),
        1 => format!(
            "the limit of {runs} triage runs per hour is reached; it tries again from {when}, \
             after 1 investigation that waited longer"
        ),
        n => format!(
            "the limit of {runs} triage runs per hour is reached; it tries again from {when}, \
             after {n} investigations that waited longer"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::{Place, place_in};
    use jiff::{SignedDuration, Timestamp};

    fn at(mins: i64) -> Timestamp {
        Timestamp::UNIX_EPOCH + SignedDuration::from_mins(mins)
    }

    fn freed(mins: i64) -> Timestamp {
        at(mins) + SignedDuration::from_hours(1) + SignedDuration::from_secs(1)
    }

    #[test]
    fn a_free_run_goes_to_the_first_waiters_only() {
        let starts = [at(0), at(10)];
        assert_eq!(place_in(&starts, 3, 0, at(20)), Place::Now);
        assert_eq!(
            place_in(&starts, 3, 1, at(20)),
            Place::Wait {
                at: freed(0),
                ahead: 1
            }
        );
    }

    #[test]
    fn each_waiter_waits_for_its_own_run_to_leave_the_hour() {
        let starts = [at(0), at(10), at(20)];
        let waits: Vec<_> = (0..3).map(|n| place_in(&starts, 3, n, at(30))).collect();
        assert_eq!(
            waits,
            vec![
                Place::Wait {
                    at: freed(0),
                    ahead: 0
                },
                Place::Wait {
                    at: freed(10),
                    ahead: 1
                },
                Place::Wait {
                    at: freed(20),
                    ahead: 2
                },
            ]
        );
    }

    #[test]
    fn a_waiter_past_the_known_runs_checks_again_when_the_newest_leaves() {
        let starts = [at(0)];
        assert_eq!(
            place_in(&starts, 1, 4, at(5)),
            Place::Wait {
                at: freed(0),
                ahead: 4
            }
        );
    }

    #[test]
    fn a_zero_hour_with_no_runs_checks_again_later() {
        assert!(matches!(
            place_in(&[], 0, 0, at(5)),
            Place::Wait { ahead: 0, .. }
        ));
    }
}
