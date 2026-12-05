//! The parts of the decision that apply state-machine events: recording their changes,
//! human commands on one incident and the periodic tick.

use std::sync::Arc;

use domovoi_core::{
    Incident, IncidentChange, IncidentEvent, IncidentId, IncidentStatus, Signal, TransitionError,
    apply,
};
use serde_json::json;

use super::command::CommandError;
use super::decide::{Builder, Write};
use super::fold::{folded_row, status_name};
use crate::events::EventKind;
use crate::suppress::in_maintenance;

fn not_allowed(err: TransitionError) -> CommandError {
    CommandError::NotAllowed(err.to_string())
}

impl Builder<'_> {
    /// Turns the state machine's changes into timeline entries and events.
    pub(super) fn record(
        &mut self,
        incident: &Incident,
        changes: &[IncidentChange],
        signal: Option<&Signal>,
        notify: bool,
    ) {
        let confirmed = changes.contains(&IncidentChange::Confirmed);
        let reopened = changes.contains(&IncidentChange::Reopened);
        for change in changes {
            match change {
                IncidentChange::Confirmed => {
                    self.event(EventKind::IncidentOpened, incident, notify);
                    self.request_triage(incident, notify);
                }
                IncidentChange::Reopened => {
                    self.event(EventKind::IncidentReopened, incident, notify);
                    self.request_triage(incident, notify);
                }
                IncidentChange::Folded {
                    occurrences,
                    quiet_for,
                } => {
                    if let Some(signal) = signal {
                        let row = folded_row(incident, signal, *occurrences, self.now);
                        self.out.writes.push(Write::Journal(row));
                        let kind = EventKind::IncidentFolded {
                            signal: signal.id(),
                            occurrences: *occurrences,
                            quiet_for: *quiet_for,
                        };
                        self.event(kind, incident, notify);
                    }
                }
                IncidentChange::SeverityChanged { from, to } => {
                    let still_pending = incident.status() == IncidentStatus::Pending;
                    if !still_pending && !confirmed && !reopened {
                        let by = signal
                            .filter(|s| s.fingerprint() != incident.fingerprint())
                            .map(|s| s.summary().to_owned());
                        let kind = EventKind::IncidentEscalated {
                            from: *from,
                            to: *to,
                            by,
                        };
                        self.event(kind, incident, notify);
                        self.request_triage(incident, notify);
                    }
                    self.timeline(
                        incident,
                        "severity.changed",
                        format!("{from:?} → {to:?}").to_lowercase(),
                        json!({ "from": from, "to": to }),
                    );
                }
                IncidentChange::StatusChanged { from, to } => {
                    self.timeline(
                        incident,
                        "status.changed",
                        format!("{} → {}", status_name(*from), status_name(*to)),
                        json!({ "from": from, "to": to }),
                    );
                    match (from, to) {
                        (_, IncidentStatus::Resolved) => {
                            self.event(EventKind::IncidentResolved, incident, notify);
                        }
                        (IncidentStatus::Muted { .. }, IncidentStatus::Open) => {
                            self.event(EventKind::IncidentUnmuted, incident, notify);
                        }
                        _ => {}
                    }
                }
                IncidentChange::Dropped | IncidentChange::ValueRecorded { .. } => {}
            }
        }
    }

    /// Applies a human command to one active incident.
    pub(super) fn human(
        &mut self,
        id: IncidentId,
        event: IncidentEvent,
        kind: EventKind,
        by: &str,
    ) -> Result<(), CommandError> {
        let pos = self
            .state
            .active
            .iter()
            .position(|i| i.id() == id)
            .ok_or(CommandError::UnknownIncident(id))?;
        let mut incident = Incident::clone(&self.state.active[pos]);
        let changes =
            apply(&mut incident, event, &self.policy.incident, self.now).map_err(not_allowed)?;
        self.out
            .writes
            .push(Write::UpdateIncident(incident.clone()));
        self.timeline(
            &incident,
            "human.action",
            by.to_owned(),
            serde_json::Value::Null,
        );
        self.record(&incident, &changes, None, true);
        if !matches!(kind, EventKind::IncidentUnmuted) {
            self.event(kind, &incident, true);
        }
        self.state.active[pos] = Arc::new(incident);
        Ok(())
    }

    pub(super) fn tick(&mut self) {
        let mut still_active = Vec::with_capacity(self.state.active.len());
        for shared in std::mem::take(&mut self.state.active) {
            let mut incident = Incident::clone(&shared);
            let changes = match apply(
                &mut incident,
                IncidentEvent::Tick,
                &self.policy.incident,
                self.now,
            ) {
                Ok(changes) => changes,
                Err(err) => {
                    tracing::warn!(%err, incident = %incident.id(), "tick did not apply");
                    still_active.push(Arc::new(incident));
                    continue;
                }
            };
            if !changes.is_empty() {
                let notify = !in_maintenance(incident.host(), &self.state.windows, self.now);
                self.out
                    .writes
                    .push(Write::UpdateIncident(incident.clone()));
                self.record(&incident, &changes, None, notify);
            }
            if incident.status() == IncidentStatus::Resolved {
                self.state.resolved.insert(incident.fingerprint(), incident);
            } else {
                still_active.push(Arc::new(incident));
            }
        }
        self.state.active = still_active;
    }
}
