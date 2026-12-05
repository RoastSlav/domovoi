//! What is said about an incident that follows its cause: nothing in its thread, and its card,
//! if it has one, kept up to date. Its parent speaks for both.

use domovoi_core::{Incident, NotifyState};

use super::NotifyAction;
use crate::events::EventKind;

/// The actions for `kind` on `incident` when it follows its parent, or `None` when it does
/// not, or when the event needs a person whatever caused it.
pub(super) fn quiet(
    incident: &Incident,
    kind: &EventKind,
    state: &mut NotifyState,
) -> Option<Vec<NotifyAction>> {
    incident.follows()?;
    let card_only = || {
        if state.messages.is_empty() {
            Vec::new()
        } else {
            vec![NotifyAction::UpdateCard {
                incident: incident.id(),
            }]
        }
    };
    match kind {
        // A question needs a person, whatever caused the incident.
        EventKind::QuestionAsked { .. } => None,
        // This incident is a cause too: its own followers are named on it.
        EventKind::IncidentAffects { .. } | EventKind::IncidentUnaffected { .. } => None,
        // Unlinking ends the link before this event: it never arrives for a follower.
        EventKind::IncidentUnlinked { .. } => None,
        EventKind::IncidentOpened
        | EventKind::IncidentReopened
        | EventKind::IncidentFolded { .. }
        | EventKind::TriageRequested
        | EventKind::TriageDegraded { .. }
        | EventKind::IncidentOutlivedCause { .. }
        | EventKind::LinkProposed { .. } => Some(Vec::new()),
        EventKind::IncidentLinked { .. } => {
            // A finding held for quiet hours or a host's summary is not released on its own:
            // its cause is.
            state.held = None;
            Some(card_only())
        }
        EventKind::IncidentGrouped { .. }
        | EventKind::IncidentEscalated { .. }
        | EventKind::IncidentResolved
        | EventKind::IncidentAcked { .. }
        | EventKind::IncidentMuted { .. }
        | EventKind::IncidentUnmuted
        | EventKind::TriageCompleted { .. }
        | EventKind::ExecutionChanged { .. } => Some(card_only()),
    }
}
