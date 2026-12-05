//! The pure decision function: given what is known and one command, what to store and
//! what to publish. No I/O, no clock, no async (ADR 0011).

use std::collections::BTreeMap;
use std::sync::Arc;

use domovoi_core::ports::{IncidentTimelineEntry, JournalDraft};
use domovoi_core::{
    AckRule, Fingerprint, Incident, IncidentChange, IncidentEvent, IncidentId, IncidentStatus,
    MaintenanceWindow, Signal, SignalStatus, TransitionError, apply,
};
use jiff::Timestamp;
use serde_json::json;

use super::command::{Command, CommandError};
use crate::correlate::{Candidates, Target, correlate_with};
use crate::events::{DomainEvent, EventKind};
use crate::policy::EnginePolicy;

/// What the manager knows when it decides.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    /// Every active incident.
    pub active: Vec<Arc<Incident>>,
    /// The most recently resolved incident per fingerprint, for reopening.
    pub resolved: BTreeMap<Fingerprint, Incident>,
    /// Every ack rule.
    pub acks: Vec<AckRule>,
    /// Maintenance windows of the hosts involved.
    pub windows: Vec<MaintenanceWindow>,
    /// The owner's relations that may link incidents; see [`crate::links`].
    pub relations: Vec<domovoi_core::knowledge::Relation>,
    /// For [`Command::AttachTriage`]: relations the owner turned down, never proposed again.
    pub refused: Vec<domovoi_core::ProposedEdge>,
    /// For [`Command::AttachTriage`] and [`Command::SetVerdict`]: the incident, loaded even
    /// when resolved.
    pub triaged: Option<Incident>,
    /// For [`Command::RecordFollowUp`]: the incident's timeline as it is now, so a
    /// follow-up answer whose request started before a clear is recognized as stale
    /// and dropped.
    pub timeline: Vec<IncidentTimelineEntry>,
    /// For [`Command::Ingest`]: each signal's fingerprint, in order, when the caller already
    /// computed them. Empty, or of another length than the batch, means deciding computes
    /// them itself.
    pub fingerprints: Vec<Fingerprint>,
}

/// One store write, applied in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Write {
    /// Store a signal, linked to an incident if it belongs to one.
    InsertSignal(Signal, Option<IncidentId>),
    /// Store a new incident.
    InsertIncident(Incident),
    /// Replace a stored incident.
    UpdateIncident(Incident),
    /// Append to an incident's timeline.
    Timeline(IncidentTimelineEntry),
    /// Delete a pending incident that resolved before confirmation.
    DiscardPending(IncidentId),
    /// Append a journal row that has no `incident_events` twin, in the same commit.
    Journal(JournalDraft),
}

/// The outcome of one command.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Decision {
    /// Store these, in order.
    pub writes: Vec<Write>,
    /// Then publish these, in order.
    pub events: Vec<DomainEvent>,
    /// Pending incidents dropped before confirmation.
    pub flaps: u32,
}

/// Accumulates writes and events while one command is decided.
pub(super) struct Builder<'a> {
    pub(super) state: State,
    pub(super) policy: &'a EnginePolicy,
    pub(super) now: Timestamp,
    pub(super) out: Decision,
}

impl Builder<'_> {
    pub(super) fn timeline(
        &mut self,
        incident: &Incident,
        kind: &str,
        summary: String,
        detail: serde_json::Value,
    ) {
        self.out.writes.push(Write::Timeline(IncidentTimelineEntry {
            incident: incident.id(),
            at: self.now,
            kind: kind.to_owned(),
            summary,
            detail,
        }));
    }

    pub(super) fn event(&mut self, kind: EventKind, incident: &Incident, notify: bool) {
        self.out
            .events
            .push(DomainEvent::new(kind, incident, notify));
    }

    fn firing_event(signal: &Signal) -> IncidentEvent {
        IncidentEvent::Firing {
            severity: signal.severity(),
            class: signal.class(),
            observed_at: signal.observed_at(),
            value: signal.evidence().tracked_value(),
        }
    }

    fn ingest(&mut self, signal: &Signal, fingerprint: Fingerprint) {
        self.merge_twins(signal, fingerprint);
        let target = {
            let candidates = Candidates {
                active: &self.state.active,
                recent_resolved: self.state.resolved.get(&fingerprint),
            };
            correlate_with(signal, &fingerprint, &candidates, self.policy, self.now)
        };
        // Grouping never lets a signal past the rules that would have kept it from opening an
        // incident of its own.
        let opens = matches!(target, Target::New | Target::Reopen(_) | Target::Join(_));
        if opens && let Some(kept) = super::expected::explained(&self.state.acks, signal, self.now)
        {
            return self.out.writes.push(Write::InsertSignal(kept, None));
        }
        // A vanished listener opens an incident only when a person said it was expected.
        let expected_gone = if opens {
            match super::expected::gone_listener(&self.state.acks, signal, self.now) {
                super::expected::Gone::Unexpected(kept) => {
                    return self.out.writes.push(Write::InsertSignal(kept, None));
                }
                super::expected::Gone::Expected(kept) => Some(kept),
                super::expected::Gone::NotApplicable => None,
            }
        } else {
            None
        };
        let signal = expected_gone.as_ref().unwrap_or(signal);
        match target {
            Target::Ignore => {
                self.out
                    .writes
                    .push(Write::InsertSignal(signal.clone(), None));
            }
            Target::New => self.open_new(signal),
            Target::Existing(id) => self.fold_into(signal, fingerprint, id, false),
            Target::Join(id) => self.fold_into(signal, fingerprint, id, true),
            Target::Reopen(id) => self.reopen(signal, fingerprint, id),
        }
    }

    fn open_new(&mut self, signal: &Signal) {
        let mut incident = Incident::new_pending(signal, self.now);
        let changes = match apply(
            &mut incident,
            Self::firing_event(signal),
            &self.policy.incident,
            self.now,
        ) {
            Ok(changes) => changes,
            Err(err) => {
                tracing::warn!(%err, "a new incident rejected its first signal");
                self.out
                    .writes
                    .push(Write::InsertSignal(signal.clone(), None));
                return;
            }
        };
        let notify = self.notify_for(signal, &incident, true);
        self.out
            .writes
            .push(Write::InsertIncident(incident.clone()));
        self.out
            .writes
            .push(Write::InsertSignal(signal.clone(), Some(incident.id())));
        self.timeline(
            &incident,
            "incident.created",
            signal.summary().to_owned(),
            json!({ "signal": signal.id() }),
        );
        self.record(&incident, &changes, Some(signal), notify);
        self.state.active.push(Arc::new(incident));
    }

    fn fold_into(&mut self, signal: &Signal, fingerprint: Fingerprint, id: IncidentId, join: bool) {
        let Some(pos) = self.state.active.iter().position(|i| i.id() == id) else {
            self.out
                .writes
                .push(Write::InsertSignal(signal.clone(), None));
            return;
        };
        let mut incident = Incident::clone(&self.state.active[pos]);
        let firing = signal.status() == SignalStatus::Firing;
        if join || incident.is_unconfirmed(&fingerprint) {
            if self.join(&mut incident, signal, fingerprint) {
                self.state.active[pos] = Arc::new(incident);
                return;
            }
        } else if !incident.is_member(&fingerprint) {
            // A listener's twin: the same problem, a member at once.
            incident.relate(fingerprint, firing);
            incident.describe_member(signal);
            self.timeline(
                &incident,
                "incident.grouped",
                format!("grouped {}", signal.check()),
                json!({ "fingerprint": fingerprint, "check": signal.check(), "source": signal.source() }),
            );
        }
        let still_firing = incident.mark_member(fingerprint, firing);
        let event = if firing {
            Self::firing_event(signal)
        } else if still_firing {
            // Another member of this group still fires: keep the incident open.
            self.out
                .writes
                .push(Write::UpdateIncident(incident.clone()));
            self.out
                .writes
                .push(Write::InsertSignal(signal.clone(), Some(id)));
            self.state.active[pos] = Arc::new(incident);
            return;
        } else {
            IncidentEvent::Resolved {
                observed_at: signal.observed_at(),
            }
        };
        let changes = match apply(&mut incident, event, &self.policy.incident, self.now) {
            Ok(changes) => changes,
            Err(err) => {
                tracing::warn!(%err, incident = %id, "a signal did not apply");
                self.out
                    .writes
                    .push(Write::InsertSignal(signal.clone(), Some(id)));
                return;
            }
        };
        if changes.contains(&IncidentChange::Dropped) {
            self.out
                .writes
                .push(Write::InsertSignal(signal.clone(), None));
            self.out.writes.push(Write::DiscardPending(id));
            self.out.flaps += 1;
            self.state.active.remove(pos);
            return;
        }
        let notify = self.notify_for_fold(signal, &incident, &changes);
        self.out
            .writes
            .push(Write::UpdateIncident(incident.clone()));
        self.out
            .writes
            .push(Write::InsertSignal(signal.clone(), Some(id)));
        self.record(&incident, &changes, Some(signal), notify);
        if changes
            .iter()
            .any(|c| matches!(c, IncidentChange::Folded { .. }))
        {
            self.security_event(&incident, signal);
        }
        if incident.status() == IncidentStatus::Resolved {
            self.state.active.remove(pos);
            self.state.resolved.insert(incident.fingerprint(), incident);
        } else {
            self.state.active[pos] = Arc::new(incident);
        }
    }

    fn reopen(&mut self, signal: &Signal, fingerprint: Fingerprint, id: IncidentId) {
        let Some(mut incident) = self.state.resolved.get(&fingerprint).cloned() else {
            self.open_new(signal);
            return;
        };
        let changes = match apply(
            &mut incident,
            Self::firing_event(signal),
            &self.policy.incident,
            self.now,
        ) {
            Ok(changes) => changes,
            // Past the window after all: a new incident.
            Err(TransitionError::ReopenWindowElapsed) => {
                self.state.resolved.remove(&fingerprint);
                self.open_new(signal);
                return;
            }
            Err(err) => {
                tracing::warn!(%err, incident = %id, "a reopening signal did not apply");
                self.out
                    .writes
                    .push(Write::InsertSignal(signal.clone(), None));
                return;
            }
        };
        incident.mark_member(fingerprint, true);
        let notify = self.notify_for(signal, &incident, true);
        self.out
            .writes
            .push(Write::UpdateIncident(incident.clone()));
        self.out
            .writes
            .push(Write::InsertSignal(signal.clone(), Some(id)));
        self.record(&incident, &changes, Some(signal), notify);
        // After the status change, so the event belongs to the new episode.
        self.security_event(&incident, signal);
        self.state.resolved.remove(&fingerprint);
        self.state.active.push(Arc::new(incident));
    }
}

/// Decides what `command` does to `state` at `now`: the writes to store and the events to
/// publish once they are stored. An error means nothing is written.
pub fn decide(
    state: &State,
    command: &Command,
    policy: &EnginePolicy,
    now: Timestamp,
) -> Result<Decision, CommandError> {
    let mut builder = Builder {
        state: state.clone(),
        policy,
        now,
        out: Decision::default(),
    };
    match command {
        Command::Ingest(signals) => {
            let known = state.fingerprints.len() == signals.len();
            for (at, signal) in signals.iter().enumerate() {
                let fingerprint = match state.fingerprints.get(at) {
                    Some(fingerprint) if known => *fingerprint,
                    _ => signal.fingerprint(),
                };
                builder.ingest(signal, fingerprint);
            }
        }
        Command::Ack { incident, by } => builder.human(
            *incident,
            IncidentEvent::Ack { by: *by },
            EventKind::IncidentAcked { by: *by },
            &format!("acked by user:{by}"),
        )?,
        Command::Mute {
            incident,
            until,
            by,
        } => builder.human(
            *incident,
            IncidentEvent::Mute { until: *until },
            EventKind::IncidentMuted { until: *until },
            &format!("muted by user:{by} until {until}"),
        )?,
        Command::Unmute { incident } => builder.human(
            *incident,
            IncidentEvent::Unmute,
            EventKind::IncidentUnmuted,
            "unmuted",
        )?,
        Command::Dismiss {
            incident,
            by,
            reason,
        } => return super::dismiss::dismiss(state, *incident, *by, reason, policy, now),
        Command::ConfirmByOwner {
            incident,
            by,
            reason,
            answer,
        } => {
            return super::dismiss::confirm_by_owner(
                state, *incident, *by, reason, answer, policy, now,
            );
        }
        Command::DenyByOwner {
            incident,
            by,
            answer,
        } => return super::dismiss::deny_by_owner(state, *incident, *by, answer, now),
        Command::Tick => builder.tick(),
        Command::ConfirmLink {
            incident,
            by,
            relation,
        } => builder.confirm_link(*incident, *by, *relation)?,
        Command::Unlink { incident, by } => builder.unlink(*incident, *by)?,
        Command::AttachTriage {
            incident,
            outcome,
            tokens,
            seen_until,
        } => {
            let mut out = super::annotate::attach(state, *incident, outcome, tokens, now)?;
            if let Some(seen) = seen_until {
                super::events::mark_seen(&mut out, *seen);
            }
            return Ok(out);
        }
        Command::RecordFollowUp { .. } => {
            return Ok(super::annotate::record_follow_up(command, state, now));
        }
        Command::RecordToolUse { .. } => {
            return Ok(super::annotate::record(command, now));
        }
        Command::ClearFollowUps { incident, by } => {
            return Ok(super::annotate::clear_follow_ups(*incident, *by, now));
        }
        Command::RecapSecurityVerdict { incident } => {
            return super::annotate::recap_security(state, *incident, now);
        }
        Command::SetVerdict { incident, verdict } => {
            return super::annotate::set_verdict(state, *incident, *verdict, now);
        }
        Command::ReviewFirstScan { incident, by } => {
            return super::annotate::review_first_scan(state, *incident, *by, now);
        }
    }
    builder.link_pass();
    Ok(builder.out)
}
