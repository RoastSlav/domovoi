//! Which incident events a notifier is told about, read from the incident's stored
//! status and severity changes.

use domovoi_core::ports::{MessageKind, StoredIncidentEvent};
use domovoi_core::{Incident, IncidentStatus, Severity};
use jiff::Timestamp;

/// One incident event a notifier may be sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Projected {
    /// The `incident_events.seq` it stands for.
    pub(super) seq: u64,
    /// When it happened.
    pub(super) at: Timestamp,
    /// Opened, escalated, reopened or resolved.
    pub(super) kind: MessageKind,
    /// The incident's severity at that moment.
    pub(super) severity: Severity,
    /// The severity before, for an escalation.
    pub(super) previous: Option<Severity>,
}

fn status(detail: &serde_json::Value, key: &str) -> Option<IncidentStatus> {
    serde_json::from_value(detail.get(key)?.clone()).ok()
}

fn severity(detail: &serde_json::Value, key: &str) -> Option<Severity> {
    serde_json::from_value(detail.get(key)?.clone()).ok()
}

/// The events among `stored` (the incident's status and severity changes after a marker, in
/// order) that a notifier hears about: the four incident events and nothing else.
///
/// A severity change before the incident was confirmed is not an escalation, and neither is
/// any change of an incident that is still pending. The severity of an event is the one the
/// incident had then: the `from` of the next severity change, or the current severity.
pub(super) fn project(stored: &[StoredIncidentEvent], incident: &Incident) -> Vec<Projected> {
    let mut out = Vec::new();
    for (index, entry) in stored.iter().enumerate() {
        let later = &stored[index + 1..];
        let then = later
            .iter()
            .find(|next| next.kind == "severity.changed")
            .and_then(|next| severity(&next.detail, "from"))
            .unwrap_or_else(|| incident.severity());
        let event = |kind, severity, previous| Projected {
            seq: entry.seq,
            at: entry.at,
            kind,
            severity,
            previous,
        };
        match entry.kind.as_str() {
            "status.changed" => {
                let (Some(from), Some(to)) =
                    (status(&entry.detail, "from"), status(&entry.detail, "to"))
                else {
                    continue;
                };
                match (from, to) {
                    (IncidentStatus::Pending, IncidentStatus::Open) => {
                        out.push(event(MessageKind::IncidentOpened, then, None));
                    }
                    (IncidentStatus::Resolved, IncidentStatus::Open) => {
                        out.push(event(MessageKind::IncidentReopened, then, None));
                    }
                    (IncidentStatus::Pending, _) => {}
                    (_, IncidentStatus::Resolved) => {
                        out.push(event(MessageKind::IncidentResolved, then, None));
                    }
                    _ => {}
                }
            }
            "severity.changed" => {
                let (Some(from), Some(to)) = (
                    severity(&entry.detail, "from"),
                    severity(&entry.detail, "to"),
                ) else {
                    continue;
                };
                // A change made while the incident was still pending, or in the step that
                // confirmed it, comes before the incident's opening in the list.
                let before_opening = later
                    .iter()
                    .find(|next| next.kind == "status.changed")
                    .and_then(|next| {
                        Some((status(&next.detail, "from")?, status(&next.detail, "to")?))
                    })
                    .is_some_and(|change| {
                        change == (IncidentStatus::Pending, IncidentStatus::Open)
                    });
                if to > from && !before_opening && incident.status() != IncidentStatus::Pending {
                    out.push(event(MessageKind::IncidentEscalated, to, Some(from)));
                }
            }
            _ => {}
        }
    }
    out
}

/// The name an event goes by in the marker's `last_kind`.
pub(super) fn kind_label(kind: MessageKind) -> &'static str {
    match kind {
        MessageKind::IncidentOpened => "incident.opened",
        MessageKind::IncidentEscalated => "incident.escalated",
        MessageKind::IncidentReopened => "incident.reopened",
        MessageKind::IncidentResolved => "incident.resolved",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use domovoi_testkit::build::{T0, open_incident};
    use serde_json::json;

    use super::*;

    fn stored(
        seq: u64,
        kind: &str,
        from: serde_json::Value,
        to: serde_json::Value,
    ) -> StoredIncidentEvent {
        StoredIncidentEvent {
            seq,
            at: T0,
            kind: kind.to_owned(),
            detail: json!({ "from": from, "to": to }),
        }
    }

    fn status(seq: u64, from: &str, to: &str) -> StoredIncidentEvent {
        stored(
            seq,
            "status.changed",
            json!({"type": from}),
            json!({"type": to}),
        )
    }

    fn rise(seq: u64, from: &str, to: &str) -> StoredIncidentEvent {
        stored(seq, "severity.changed", json!(from), json!(to))
    }

    #[test]
    fn only_the_four_events_are_projected_with_the_severity_of_their_time() {
        let incident = open_incident(domovoi_core::HostId::new(), "disk.free", None).unwrap();
        let now = incident.severity();
        let log = [
            rise(1, "info", "warning"),
            status(2, "pending", "open"),
            rise(3, "warning", "critical"),
            status(4, "open", "acked"),
            status(5, "acked", "resolved"),
            status(6, "resolved", "open"),
        ];
        let got: Vec<_> = project(&log, &incident)
            .into_iter()
            .map(|e| (e.seq, e.kind, e.severity, e.previous))
            .collect();
        assert_eq!(
            got,
            [
                (2, MessageKind::IncidentOpened, Severity::Warning, None),
                (
                    3,
                    MessageKind::IncidentEscalated,
                    Severity::Critical,
                    Some(Severity::Warning)
                ),
                (5, MessageKind::IncidentResolved, now, None),
                (6, MessageKind::IncidentReopened, now, None),
            ],
            "the pending-phase rise, the ack and the order are all accounted for"
        );
    }
}
