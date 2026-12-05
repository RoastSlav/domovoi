//! Domain events: what changed, published on the broadcast bus after it is stored.

use std::collections::BTreeMap;

use domovoi_core::{
    ExecutionId, Incident, IncidentId, RelationId, Severity, SignalId, TriageOutcome, UserId,
};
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
    /// Another problem joined an open incident as a new member: another view of the same
    /// target, or part of the same burst on its host.
    IncidentGrouped {
        /// What the joining signal said.
        summary: String,
    },
    /// An active incident's severity rose.
    IncidentEscalated {
        /// The severity before.
        from: Severity,
        /// The severity now.
        to: Severity,
        /// What the signal that raised it said, when it came from a member of the incident
        /// rather than its own check: the card's title names something else.
        by: Option<String>,
    },
    /// The incident now follows the open incident that caused it, and goes quiet.
    IncidentLinked {
        /// The incident it follows.
        parent: IncidentId,
        /// The parent's title.
        parent_title: String,
        /// The owner's relation that linked them, if one did.
        relation: Option<RelationId>,
    },
    /// Triage proposed the incident this one follows; the owner decides.
    LinkProposed {
        /// The incident it would follow.
        parent: IncidentId,
        /// Its title.
        parent_title: String,
        /// Triage's reason.
        why: String,
    },
    /// An incident that followed this one no longer does: the owner said it was not caused
    /// by it.
    IncidentUnaffected {
        /// The incident that followed.
        child: IncidentId,
    },
    /// The owner unlinked the incident from its cause, or turned down a proposed one.
    IncidentUnlinked {
        /// The incident it followed, or would have.
        parent: IncidentId,
        /// Whether only a proposal was turned down: the incident never went quiet.
        proposal: bool,
    },
    /// Another incident now follows this one: this one caused it.
    IncidentAffects {
        /// The incident that follows.
        child: IncidentId,
        /// Its title.
        child_title: String,
    },
    /// The incident followed a parent that resolved or went away while it kept firing: the
    /// link ended and it speaks for itself again.
    IncidentOutlivedCause {
        /// The incident it followed.
        parent: IncidentId,
        /// The parent's title.
        parent_title: String,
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
