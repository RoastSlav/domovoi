//! What to say about one domain event. Pure.

use domovoi_core::triage::reports_security_events;
use domovoi_core::{HeldItem, Incident, IncidentId, NotifyState, Severity};
use jiff::{SignedDuration, Timestamp};

use super::joining::Joining;
use super::quiet::in_quiet_hours;
use super::settings::NotifySettings;
use super::text::{human, ordinal};
use crate::events::{DomainEvent, EventKind};

/// One thing to deliver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotifyAction {
    /// Post the incident's card and open its thread.
    PostCard {
        /// Which incident.
        incident: IncidentId,
    },
    /// Rebuild and edit the posted card.
    UpdateCard {
        /// Which incident.
        incident: IncidentId,
    },
    /// Post one line in the incident's thread.
    ThreadReply {
        /// Which incident.
        incident: IncidentId,
        /// The line.
        text: String,
    },
    /// Keep the alert for the end of quiet hours.
    Hold {
        /// Which incident.
        incident: IncidentId,
        /// What will be said then.
        item: HeldItem,
    },
}

/// The deliveries for one event and the notification state after them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// Deliver these, in order. Empty means say nothing.
    pub actions: Vec<NotifyAction>,
    /// Store this as the incident's new notification state.
    pub state: NotifyState,
}

/// The line an alert is summarised as when held.
#[must_use]
pub fn held_line(incident: &Incident) -> String {
    let severity = incident.severity().to_string();
    format!("[{severity}] {}", incident.title())
}

/// Whether a card for the incident was posted on some platform.
fn posted(state: &NotifyState) -> bool {
    !state.messages.is_empty()
}

/// A card change for an incident, posting the card instead when none is out yet and
/// nothing is held. Triage results and action changes use this too.
#[must_use]
pub fn card_changed(incident: &Incident, state: &NotifyState) -> Vec<NotifyAction> {
    let id = incident.id();
    if posted(state) {
        vec![NotifyAction::UpdateCard { incident: id }]
    } else if state.is_held() || state.summarized {
        Vec::new()
    } else {
        vec![NotifyAction::PostCard { incident: id }]
    }
}

fn opened(
    incident: &Incident,
    state: &mut NotifyState,
    settings: &NotifySettings,
    now: Timestamp,
    reopened: bool,
    joining: Option<&Joining>,
) -> Vec<NotifyAction> {
    let id = incident.id();
    if let Some(join) = joining.filter(|j| j.holds(incident.opened_at(), now))
        && incident.severity() < Severity::Critical
        && !posted(state)
    {
        let item = HeldItem {
            line: held_line(incident),
            severity: incident.severity(),
            held_at: now,
            resolved: false,
            release_at: Some(join.release_at(now)),
            group: Some(join.host.clone()),
            late: !join.is_open(now),
        };
        state.held = Some(item.clone());
        state.first_alert_at.get_or_insert(now);
        return vec![NotifyAction::Hold { incident: id, item }];
    }
    if in_quiet_hours(now, settings) && incident.severity() < Severity::Critical {
        let item = HeldItem {
            line: held_line(incident),
            severity: incident.severity(),
            held_at: now,
            resolved: false,
            release_at: None,
            group: None,
            late: false,
        };
        state.held = Some(item.clone());
        state.first_alert_at.get_or_insert(now);
        return vec![NotifyAction::Hold { incident: id, item }];
    }
    state.held = None;
    state.last_reminder_at = None;
    state.first_alert_at = Some(now);
    if reopened && posted(state) {
        let text = format!("Back again: {}", incident.title());
        return vec![
            NotifyAction::UpdateCard { incident: id },
            NotifyAction::ThreadReply { incident: id, text },
        ];
    }
    vec![NotifyAction::PostCard { incident: id }]
}

/// How many times its usual pace a lull must be before a firing counts as a return.
const RETURN_PACES: i32 = 3;

/// The incident's pace between firings: the shortest lull seen, or, before the first fold,
/// the time its confirmation took (one check interval for a check that confirms on its
/// second run).
fn cadence(incident: &Incident, state: &NotifyState) -> Option<SignedDuration> {
    state
        .fold_cadence_secs
        .map(SignedDuration::from_secs)
        .or_else(|| {
            incident
                .confirmed_at()
                .map(|at| at.duration_since(incident.opened_at()))
        })
        .filter(|pace| pace.is_positive())
}

/// Whether a firing after `quiet_for` without one is the condition coming back, not going on.
fn came_back(
    quiet_for: SignedDuration,
    pace: Option<SignedDuration>,
    settings: &NotifySettings,
) -> bool {
    let floor = pace
        .and_then(|pace| pace.checked_mul(RETURN_PACES))
        .map_or(settings.fold_quiet_gap, |paces| {
            paces.max(settings.fold_quiet_gap)
        });
    quiet_for >= floor
}

fn folded(
    incident: &Incident,
    occurrences: u32,
    quiet_for: SignedDuration,
    state: &mut NotifyState,
    settings: &NotifySettings,
    now: Timestamp,
) -> Vec<NotifyAction> {
    if !posted(state) {
        return Vec::new();
    }
    // A security event is not in the verdict the card shows: the card is edited to say so,
    // however recently a reply was posted.
    let mut actions = Vec::new();
    if reports_security_events(incident.check()) && !incident.is_monitoring_blind() {
        actions.push(NotifyAction::UpdateCard {
            incident: incident.id(),
        });
    }
    let pace = cadence(incident, state);
    let returned = came_back(quiet_for, pace, settings);
    if quiet_for.is_positive() {
        let shortest = pace.map_or(quiet_for, |pace| pace.min(quiet_for));
        state.fold_cadence_secs = Some(shortest.as_secs());
    }
    // A condition that is simply still there was said when it opened; the card shows it and
    // the reminder repeats it. Only its return is news.
    if !returned {
        return actions;
    }
    let due = state
        .last_fold_reply_at
        .is_none_or(|last| now.duration_since(last) >= settings.fold_every);
    if !due {
        state.folds_since_reply = state.folds_since_reply.saturating_add(1);
        return actions;
    }
    let since = state.first_alert_at.unwrap_or(incident.opened_at());
    let more = match state.folds_since_reply {
        0 => String::new(),
        n => format!(", +{n} more"),
    };
    let text = format!(
        "Back after {} quiet: {} ({} time in {}{more})",
        human(quiet_for),
        incident.title(),
        ordinal(occurrences),
        human(now.duration_since(since))
    );
    state.last_fold_reply_at = Some(now);
    state.folds_since_reply = 0;
    actions.push(NotifyAction::ThreadReply {
        incident: incident.id(),
        text,
    });
    actions
}

/// What to deliver for `event`, given what was said before (`state`).
#[must_use]
pub fn plan(
    event: &DomainEvent,
    state: &NotifyState,
    settings: &NotifySettings,
    now: Timestamp,
) -> Plan {
    plan_with(event, state, settings, now, None)
}

/// [`plan`] for an incident of a host that is still settling in: its non-critical findings
/// are held for the host's summary instead of getting a card each.
#[must_use]
pub fn plan_with(
    event: &DomainEvent,
    state: &NotifyState,
    settings: &NotifySettings,
    now: Timestamp,
    joining: Option<&Joining>,
) -> Plan {
    let mut state = state.clone();
    if !event.notify {
        return Plan {
            actions: Vec::new(),
            state,
        };
    }
    let incident = &event.incident;
    let id = incident.id();
    if let Some(actions) = super::follow::quiet(incident, &event.kind, &mut state) {
        return Plan { actions, state };
    }
    let actions = match &event.kind {
        EventKind::IncidentOpened => opened(incident, &mut state, settings, now, false, joining),
        EventKind::IncidentReopened => opened(incident, &mut state, settings, now, true, joining),
        EventKind::IncidentFolded {
            occurrences,
            quiet_for,
            ..
        } => folded(
            incident,
            *occurrences,
            *quiet_for,
            &mut state,
            settings,
            now,
        ),
        // Linking is said on the parent, through its own event; a proposal waits on the card
        // for the owner.
        EventKind::IncidentLinked { .. } | EventKind::LinkProposed { .. } => {
            card_changed(incident, &state)
                .into_iter()
                .filter(|a| matches!(a, NotifyAction::UpdateCard { .. }))
                .collect()
        }
        EventKind::IncidentAffects { child_title, .. } => {
            if posted(&state) {
                vec![
                    NotifyAction::ThreadReply {
                        incident: id,
                        text: format!("Also affected: {child_title}"),
                    },
                    NotifyAction::UpdateCard { incident: id },
                ]
            } else {
                Vec::new()
            }
        }
        EventKind::IncidentUnaffected { .. } => card_changed(incident, &state)
            .into_iter()
            .filter(|a| matches!(a, NotifyAction::UpdateCard { .. }))
            .collect(),
        // A turned-down proposal only leaves the card; an unlinked incident speaks again.
        EventKind::IncidentUnlinked { proposal: true, .. } => card_changed(incident, &state)
            .into_iter()
            .filter(|a| matches!(a, NotifyAction::UpdateCard { .. }))
            .collect(),
        EventKind::IncidentUnlinked {
            proposal: false, ..
        } => {
            if posted(&state) {
                vec![
                    NotifyAction::ThreadReply {
                        incident: id,
                        text: "Unlinked: this is its own problem again".to_owned(),
                    },
                    NotifyAction::UpdateCard { incident: id },
                ]
            } else {
                opened(incident, &mut state, settings, now, false, joining)
            }
        }
        // The cause is gone and this is still failing: it speaks for itself again.
        EventKind::IncidentOutlivedCause { parent_title, .. } => {
            if posted(&state) {
                vec![
                    NotifyAction::ThreadReply {
                        incident: id,
                        text: format!("Still failing after its cause resolved: {parent_title}"),
                    },
                    NotifyAction::UpdateCard { incident: id },
                ]
            } else {
                opened(incident, &mut state, settings, now, false, joining)
            }
        }
        // A new problem in the incident is said once, under its card, which lists it too.
        EventKind::IncidentGrouped { summary } => {
            if posted(&state) {
                vec![
                    NotifyAction::ThreadReply {
                        incident: id,
                        text: format!("Also part of this: {summary}"),
                    },
                    NotifyAction::UpdateCard { incident: id },
                ]
            } else {
                Vec::new()
            }
        }
        EventKind::IncidentEscalated { to, by, .. } => {
            if let Some(held) = &mut state.held {
                held.severity = *to;
                held.line = held_line(incident);
                if *to >= Severity::Critical {
                    // Critical alerts do not wait for quiet hours to end.
                    state.held = None;
                    state.first_alert_at = Some(now);
                    vec![NotifyAction::PostCard { incident: id }]
                } else {
                    Vec::new()
                }
            } else if state.summarized && *to >= Severity::Critical {
                // It was only in a summary; a critical finding gets its own card.
                state.summarized = false;
                state.first_alert_at = Some(now);
                vec![NotifyAction::PostCard { incident: id }]
            } else if posted(&state) {
                let text = format!(
                    "Escalated to {to}: {}",
                    by.as_deref().unwrap_or(incident.title())
                );
                vec![
                    NotifyAction::ThreadReply { incident: id, text },
                    NotifyAction::UpdateCard { incident: id },
                ]
            } else {
                card_changed(incident, &state)
            }
        }
        EventKind::IncidentResolved => {
            if let Some(held) = &mut state.held {
                held.resolved = true;
                Vec::new()
            } else if posted(&state) {
                let after = human(now.duration_since(incident.opened_at()));
                vec![
                    NotifyAction::ThreadReply {
                        incident: id,
                        text: format!("Resolved after {after}"),
                    },
                    NotifyAction::UpdateCard { incident: id },
                ]
            } else if state.summarized || state.first_alert_at.is_some() {
                // It was told only in a summary or a quiet-hours release: the card says
                // that it is over.
                state.summarized = false;
                vec![NotifyAction::PostCard { incident: id }]
            } else {
                Vec::new()
            }
        }
        EventKind::IncidentAcked { .. }
        | EventKind::IncidentMuted { .. }
        | EventKind::IncidentUnmuted => {
            if posted(&state) {
                vec![NotifyAction::UpdateCard { incident: id }]
            } else {
                Vec::new()
            }
        }
        EventKind::TriageRequested => Vec::new(),
        EventKind::QuestionAsked { text } => {
            // A question needs a person, so it is said even when the incident's card was never
            // posted: the reply posts the card (which links to the incident) and opens the
            // thread. Only an alert held for quiet hours waits, with the rest of it.
            if state.is_held() {
                Vec::new()
            } else {
                vec![NotifyAction::ThreadReply {
                    incident: id,
                    text: format!(
                        "Triage is waiting for your answer: {text} Answer it on the incident page \
                         (the link on the card). If you do not, triage continues without an answer \
                         when the question expires and the report says it asked and got none."
                    ),
                }]
            }
        }
        EventKind::TriageCompleted { .. } => card_changed(incident, &state),
        // A decided step loses its buttons: the card is rebuilt.
        EventKind::ExecutionChanged { .. } => card_changed(incident, &state),
        EventKind::TriageDegraded { reason } => {
            if posted(&state) {
                vec![NotifyAction::ThreadReply {
                    incident: id,
                    text: format!(
                        "Triage is degraded: {reason}. Alerts still go out without triage."
                    ),
                }]
            } else {
                Vec::new()
            }
        }
    };
    Plan { actions, state }
}
