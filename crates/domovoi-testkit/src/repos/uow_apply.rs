//! Applying the typed state writes of a transaction to in-memory state.

use domovoi_core::ports::{
    AggregateRef, CommitError, CommitReceipt, Expectation, Expected, JournalDraft, Observed,
    StateWrite, timeline_journal,
};
use domovoi_core::{Incident, IncidentStatus, Note};

use super::incidents::second_active;
use super::{State, set_version, version};

fn conflict(aggregate: AggregateRef, expected: Expectation, found: Observed) -> CommitError {
    CommitError::Conflict {
        aggregate,
        expected,
        found,
    }
}

/// Stores one state write, updating `receipt` and queueing mirrored journal rows.
pub(super) fn apply(
    state: &mut State,
    write: &StateWrite,
    receipt: &mut CommitReceipt,
    mirrors: &mut Vec<JournalDraft>,
) -> Result<(), CommitError> {
    match write {
        StateWrite::Signal { signal, incident } => {
            // Parity with the store: a repeat of a condition stored within
            // domovoi_core::SIGNAL_COALESCE_WINDOW folds into that row instead of growing a
            // new one, and the same id twice is still a conflict.
            let cutoff = signal
                .observed_at()
                .checked_sub(domovoi_core::SIGNAL_COALESCE_WINDOW)
                .ok();
            let fold = state
                .signals
                .iter()
                .filter(|(_, (stored, _))| {
                    stored.host() == signal.host()
                        && stored.check() == signal.check()
                        && stored.target() == signal.target()
                        && stored.status() == signal.status()
                        && cutoff.is_none_or(|lo| stored.observed_at() >= lo)
                })
                .max_by_key(|(_, (stored, _))| stored.observed_at())
                .map(|(id, _)| *id);
            if let Some(id) = fold {
                if id == signal.id() {
                    return Err(CommitError::Constraint("signal id exists".to_owned()));
                }
                state.signals.insert(id, (signal.clone(), *incident));
                return Ok(());
            }
            if state.signals.contains_key(&signal.id()) {
                return Err(CommitError::Constraint("signal id exists".to_owned()));
            }
            state
                .signals
                .insert(signal.id(), (signal.clone(), *incident));
            Ok(())
        }
        StateWrite::Incident { incident, expected } => {
            apply_incident(state, incident, *expected, receipt)
        }
        StateWrite::IncidentEvent(entry) => {
            if !state.incidents.contains_key(&entry.incident) {
                return Err(CommitError::Constraint("unknown incident".to_owned()));
            }
            state
                .timeline
                .entry(entry.incident)
                .or_default()
                .push(entry.clone());
            mirrors.push(timeline_journal(entry));
            Ok(())
        }
        StateWrite::DiscardPendingIncident { id, expected } => apply_discard(state, *id, *expected),
        StateWrite::Note { note, expected } => apply_note(state, note, *expected, receipt),
        StateWrite::Operation(write) => super::uow_operations::apply(state, write, receipt),
        StateWrite::Policy(write) => super::policy::apply(state, write),
        StateWrite::Knowledge(write) => super::knowledge_apply::apply(state, write, receipt),
        StateWrite::Conversation(write) => super::uow_conversations::apply(state, write, receipt),
        StateWrite::Install(write) => super::uow_install::apply(state, write),
        StateWrite::HelperTrust(write) => super::helper_trust::apply(state, write),
        StateWrite::Permit(write) => super::permit::apply(state, write),
        StateWrite::Containment(write) => super::containment::apply(state, write),
        StateWrite::Admin(write) => super::accounts::apply_admin(state, write),
    }
}

fn apply_incident(
    state: &mut State,
    incident: &Incident,
    expected: Expected,
    receipt: &mut CommitReceipt,
) -> Result<(), CommitError> {
    let aggregate = AggregateRef::incident(incident.id());
    let exists = state.incidents.contains_key(&incident.id());
    match expected {
        Expected::New if exists => {
            let stored = version(state, &aggregate);
            Err(conflict(
                aggregate,
                Expectation::New,
                Observed::Version(stored),
            ))
        }
        Expected::New => {
            if second_active(state, incident) {
                return Err(CommitError::Constraint(
                    "an active incident with this fingerprint exists".to_owned(),
                ));
            }
            state.incidents.insert(incident.id(), incident.clone());
            set_version(state, aggregate.clone(), 1);
            receipt.versions.push((aggregate, 1));
            Ok(())
        }
        Expected::Version(n) if !exists => Err(conflict(
            aggregate,
            Expectation::Version(n),
            Observed::Missing,
        )),
        Expected::Version(n) => {
            let stored = version(state, &aggregate);
            if stored != n {
                return Err(conflict(
                    aggregate,
                    Expectation::Version(n),
                    Observed::Version(stored),
                ));
            }
            if second_active(state, incident) {
                return Err(CommitError::Constraint(
                    "an active incident with this fingerprint exists".to_owned(),
                ));
            }
            state.incidents.insert(incident.id(), incident.clone());
            set_version(state, aggregate.clone(), n + 1);
            receipt.versions.push((aggregate, n + 1));
            Ok(())
        }
    }
}

fn apply_discard(
    state: &mut State,
    id: domovoi_core::IncidentId,
    expected: u64,
) -> Result<(), CommitError> {
    let aggregate = AggregateRef::incident(id);
    let Some(incident) = state.incidents.get(&id) else {
        return Err(conflict(
            aggregate,
            Expectation::Version(expected),
            Observed::Missing,
        ));
    };
    let stored = version(state, &aggregate);
    if stored != expected {
        return Err(conflict(
            aggregate,
            Expectation::Version(expected),
            Observed::Version(stored),
        ));
    }
    if incident.status() != IncidentStatus::Pending {
        return Err(CommitError::Constraint(
            "only pending incidents are discarded".to_owned(),
        ));
    }
    state.incidents.remove(&id);
    state.versions.remove(&aggregate);
    state.timeline.remove(&id);
    for (_, link) in state.signals.values_mut() {
        if *link == Some(id) {
            *link = None;
        }
    }
    Ok(())
}

fn apply_note(
    state: &mut State,
    note: &Note,
    expected: Expected,
    receipt: &mut CommitReceipt,
) -> Result<(), CommitError> {
    let aggregate = AggregateRef::note(note.id);
    let exists = state.notes.contains_key(&note.id);
    match expected {
        Expected::New if exists => {
            let stored = version(state, &aggregate);
            Err(conflict(
                aggregate,
                Expectation::New,
                Observed::Version(stored),
            ))
        }
        Expected::New => {
            state.notes.insert(note.id, note.clone());
            set_version(state, aggregate.clone(), 1);
            receipt.versions.push((aggregate, 1));
            Ok(())
        }
        Expected::Version(n) if !exists => Err(conflict(
            aggregate,
            Expectation::Version(n),
            Observed::Missing,
        )),
        Expected::Version(n) => {
            let stored = version(state, &aggregate);
            if stored != n {
                return Err(conflict(
                    aggregate,
                    Expectation::Version(n),
                    Observed::Version(stored),
                ));
            }
            state.notes.insert(note.id, note.clone());
            set_version(state, aggregate.clone(), n + 1);
            receipt.versions.push((aggregate, n + 1));
            Ok(())
        }
    }
}
