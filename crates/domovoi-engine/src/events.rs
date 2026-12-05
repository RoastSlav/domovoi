//! Domain events: what changed, published on the broadcast bus after it is stored.

use std::collections::BTreeMap;

use domovoi_core::{ExecutionId, Incident, Severity, SignalId, TriageOutcome, UserId};
use jiff::Timestamp;

/// What happened to an incident.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventKind {
    /// A new incident was confirmed.
    IncidentOpened,
    /// Another firing signal was folded into an active incident.
    IncidentFolded {
        /// The folded signal.
        signal: SignalId,
        /// Firing signals folded so far.
        occurrences: u32,
        /// How long the incident had not fired before this signal; see
        /// [`domovoi_core::IncidentChange::Folded`].
        quiet_for: jiff::SignedDuration,
    },
    /// An active incident's severity rose.
    IncidentEscalated {
        /// The severity before.
        from: Severity,
        /// The severity now.
        to: Severity,
    },
    /// A resolved incident fired again within the reopen window.
    IncidentReopened,
    /// The incident resolved.
    IncidentResolved,
    /// A human acknowledged it.
    IncidentAcked {
        /// Who.
        by: UserId,
    },
    /// A human muted it.
    IncidentMuted {
        /// Until when.
        until: Timestamp,
    },
    /// A mute ended, early or on time.
    IncidentUnmuted,
    /// The incident needs (fresh) triage: it opened, reopened or escalated.
    TriageRequested,
    /// Triage finished, was skipped or failed; the card shows the outcome.
    TriageCompleted {
        /// What triage produced.
        outcome: Box<TriageOutcome>,
        /// Plain chat tokens of the execution steps waiting for approval, for the card's buttons. Only
        /// their hashes are stored.
        tokens: BTreeMap<ExecutionId, String>,
    },
    /// Triage failed several times in a row; incidents go out without triage.
    TriageDegraded {
        /// Why, in one line.
        reason: String,
    },
    /// Triage asked the person a question and waits for the answer. The question is an
    /// action item, not a status line: it has its own notice.
    QuestionAsked {
        /// What is asked, already redacted.
        text: String,
    },
    /// An execution step left "awaiting approval": approved, denied, expired, cancelled or
    /// refused.
    ExecutionChanged {
        /// Which execution.
        execution: ExecutionId,
    },
}

/// One change to one incident, broadcast to every consumer.
#[derive(Debug, Clone, PartialEq)]
pub struct DomainEvent {
    /// What happened.
    pub kind: EventKind,
    /// The incident after the change.
    pub incident: Incident,
    /// Whether to tell people; `false` while a maintenance window or an ack rule applies.
    /// The incident changes state either way.
    pub notify: bool,
}

impl DomainEvent {
    /// An event of `kind` for `incident`.
    #[must_use]
    pub fn new(kind: EventKind, incident: &Incident, notify: bool) -> Self {
        Self {
            kind,
            incident: incident.clone(),
            notify,
        }
    }
}
