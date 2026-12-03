//! What a dispatch that carries a stored policy permit must still satisfy, read fresh just before
//! sending: the permit is in date, the autonomy switch is off, and no earlier run of the same
//! target has an unknown outcome nobody resolved. Shared by the unit and the containment
//! dispatch so a change to one guard cannot miss the other.

use domovoi_core::{ExecutionRecord, StepOutcome, StoredPermit};
use jiff::Timestamp;

use super::deps::AutonomyDeps;
use super::effects::{Ending, settle};
use super::execute::ExecuteError;
use super::writer::{Held, OpShared};

/// Why a permit check stopped the dispatch.
pub(super) enum Stop {
    /// The step is settled as not run, with this reason; the dispatch ends without an error.
    NotRun(&'static str),
    /// The step is refused with this reason.
    Refused(String),
    /// A read failed; nothing was dispatched and the step stays as it is.
    Failed(ExecuteError),
}

/// The permit's own expiry; checked first, before any read.
pub(super) fn permit_in_date(stored: &StoredPermit, now: Timestamp) -> Result<(), Stop> {
    if now >= stored.permit().expires_at() {
        return Err(Stop::NotRun("authorization_expired"));
    }
    Ok(())
}

/// The autonomy switch must be off and the target must have no unresolved unknown outcome.
pub(super) async fn permit_gates(
    autonomy: &AutonomyDeps,
    row: &ExecutionRecord,
) -> Result<(), Stop> {
    let step = row.step;
    let state = autonomy.permits.autonomy().await.map_err(|err| {
        tracing::warn!(%err, %step, "could not read the pause switch; not dispatching");
        Stop::Failed(ExecuteError::NotDispatched)
    })?;
    if state.paused {
        return Err(Stop::NotRun("autonomy_paused"));
    }
    if let Some(target) = &row.target {
        let unknown = autonomy
            .permits
            .unresolved_unknown(row.host, &row.contract, target)
            .await
            .map_err(|err| {
                tracing::warn!(%err, %step, "could not read unknown outcomes; not dispatching");
                Stop::Failed(ExecuteError::NotDispatched)
            })?;
        if unknown.is_some() {
            return Err(Stop::Refused("unresolved_unknown".to_owned()));
        }
    }
    Ok(())
}

/// Settles the step the way `stop` says and returns what the dispatch returns.
pub(super) async fn stopped(
    shared: &OpShared,
    held: Held,
    row: &ExecutionRecord,
    stop: Stop,
) -> Result<(), ExecuteError> {
    let (outcome, reason) = match stop {
        Stop::NotRun(reason) => (StepOutcome::NotRun, reason.to_owned()),
        Stop::Refused(reason) => (StepOutcome::Refused, reason),
        Stop::Failed(err) => return Err(err),
    };
    let ending = Ending::new(row.operation, row.step, outcome)
        .because(reason.clone())
        .holding(held);
    if let Err(err) = settle(shared, ending).await {
        tracing::debug!(%err, step = %row.step, "the result of a permit check was not recorded");
    }
    match outcome {
        StepOutcome::Refused => Err(ExecuteError::Refused(reason)),
        _ => Ok(()),
    }
}
