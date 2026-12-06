//! The model circuit breaker: the streak of runs that failed because the model did not
//! answer, the degraded advisory it raises, and what clears both.

use super::admission::{BREAKER_FIRST, BREAKER_MAX};
use super::{DEGRADED_AFTER, Shared};
use crate::advisories::triage_degraded;
use crate::events::{DomainEvent, EventKind};
use domovoi_core::Incident;
use jiff::Timestamp;

/// The failure streak and whether the degraded advisory was raised.
#[derive(Debug, Default)]
pub(crate) struct Limits {
    pub(crate) failures: u32,
    pub(crate) degraded: bool,
    /// While set and in the future, the model circuit breaker is open.
    pub(crate) down_until: Option<Timestamp>,
    /// When the current run of failures started.
    pub(crate) down_since: Option<Timestamp>,
    /// How long the next opening lasts; zero means the first length.
    pub(crate) down_gap: jiff::SignedDuration,
    /// The latest failure's reason, redacted.
    pub(crate) down_cause: String,
    /// Whether the stored advisory was looked at since the hub started. A hub that restarted
    /// while the model was down has no `degraded` flag, but the advisory is still open.
    pub(crate) advisory_checked: bool,
}

/// Guards the run window and failure streak for every gate and outcome path.
pub(crate) fn limits(shared: &Shared) -> std::sync::MutexGuard<'_, Limits> {
    shared
        .limits
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Counts a run that failed because the model did not answer usefully. Past
/// [`DEGRADED_AFTER`] in a row it opens the breaker, stores the degraded advisory and, the
/// first time, emits `TriageDegraded`. A run that reached its own limits is not counted.
pub(crate) async fn failed(shared: &Shared, incident: &Incident, reason: &str) {
    let raise = {
        let mut limits = limits(shared);
        limits.failures += 1;
        if limits.failures >= DEGRADED_AFTER {
            let now = shared.deps.clock.now();
            let gap = if limits.down_gap.is_zero() {
                BREAKER_FIRST
            } else {
                limits.down_gap
            };
            limits.down_since.get_or_insert(now);
            limits.down_until = now.checked_add(gap).ok();
            limits.down_gap = (gap + gap).min(BREAKER_MAX);
            limits.down_cause = shared.deps.redactor.redact(reason);
        }
        let first = limits.failures >= DEGRADED_AFTER && !limits.degraded;
        if first {
            limits.degraded = true;
        }
        (limits.failures >= DEGRADED_AFTER).then_some((limits.failures, first))
    };
    let deps = &shared.deps;
    let Some((failures, first)) = raise else {
        return;
    };
    let why = format!("The last {failures} triage runs failed, most recently: {reason}");
    // Stored on every failure past the threshold: a test that succeeded in between resolved
    // the notice, and a model that is still down must bring it back.
    let advisory = triage_degraded(&why, deps.clock.now());
    // Only when none is open, so "since" keeps the time the outage began.
    let open = deps
        .advisories
        .list_open()
        .await
        .is_ok_and(|open| open.iter().any(|a| a.id == advisory.id));
    if (first || !open)
        && let Err(err) = deps.advisories.upsert(&advisory).await
    {
        tracing::warn!(%err, "could not store the triage advisory");
    }
    if first {
        let event = DomainEvent::new(EventKind::TriageDegraded { reason: why }, incident, true);
        let _ = deps.bus.send(event);
    }
}

/// Records a run the model answered: the streak ends, the breaker closes and an open
/// degraded advisory is resolved.
pub(crate) async fn succeeded(shared: &Shared) {
    let clear = {
        let mut limits = limits(shared);
        let had_failures = std::mem::take(&mut limits.failures) > 0;
        if had_failures {
            shared.pull_parked.notify_one();
        }
        limits.down_until = None;
        limits.down_since = None;
        limits.down_gap = jiff::SignedDuration::ZERO;
        let was_degraded = std::mem::take(&mut limits.degraded);
        let first = !std::mem::replace(&mut limits.advisory_checked, true);
        (was_degraded, first)
    };
    // A model that answers after an outage starts the failed investigations again.
    if clear.0 {
        shared.recovered.notify_one();
    }
    // The first success after a start resolves a stored advisory a previous run left open.
    if clear.0 || clear.1 {
        let deps = &shared.deps;
        let id = triage_degraded("", deps.clock.now()).id;
        if let Err(err) = deps.advisories.resolve(id, deps.clock.now()).await {
            if clear.0 {
                tracing::warn!(%err, "could not resolve the triage advisory");
            } else {
                tracing::debug!(%err, "no open triage advisory to resolve");
            }
        }
    }
}
