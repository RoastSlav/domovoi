//! What the incident manager can be asked to do, and why it can refuse.

use std::collections::BTreeMap;

use crate::triage::ToolUse;
use domovoi_core::{
    ExecutionId, IncidentId, OperationId, Signal, StepId, TriageOutcome, UserId, Verdict,
};
use jiff::Timestamp;

/// The question a person answered, for the timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerAnswerRef {
    /// The investigation that asked.
    pub operation: OperationId,
    /// The question step.
    pub question: StepId,
    /// What the person added, if anything.
    pub note: Option<String>,
}

/// One request to the incident manager. Everything that changes an incident is one of these
/// (ADR 0011).
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Signals to correlate, in order.
    Ingest(Vec<Signal>),
    /// A human acknowledged the incident.
    Ack {
        /// Which incident.
        incident: IncidentId,
        /// Who.
        by: UserId,
    },
    /// A human muted the incident.
    Mute {
        /// Which incident.
        incident: IncidentId,
        /// Until when.
        until: Timestamp,
        /// Who.
        by: UserId,
    },
    /// A human lifted a mute.
    Unmute {
        /// Which incident.
        incident: IncidentId,
    },
    /// A human closed the incident as a known condition: it is not a real problem.
    Dismiss {
        /// Which incident.
        incident: IncidentId,
        /// Who.
        by: UserId,
        /// Why it is not a real problem.
        reason: String,
    },
    /// A person answered "yes, this was me" to the investigation's confirmation question
    /// about a security event: the incident is dismissed exactly as [`Command::Dismiss`]
    /// does, with the reason and the answer recorded.
    ConfirmByOwner {
        /// Which incident.
        incident: IncidentId,
        /// Who. The hub checked they may dismiss.
        by: UserId,
        /// The reason the dismissal records.
        reason: String,
        /// The question and note behind it.
        answer: OwnerAnswerRef,
    },
    /// A person answered "no, I didn't do this": the answer is recorded and nothing closes.
    DenyByOwner {
        /// Which incident.
        incident: IncidentId,
        /// Who.
        by: UserId,
        /// The question and note behind it.
        answer: OwnerAnswerRef,
    },
    /// Time passed: expire mutes and resolve incidents quiet past their TTL.
    Tick,
    /// Triage finished for an incident, which may have resolved meanwhile.
    AttachTriage {
        /// Which incident.
        incident: IncidentId,
        /// What triage produced.
        outcome: TriageOutcome,
        /// Plain chat tokens of the proposed actions, passed on in the event.
        tokens: BTreeMap<ExecutionId, String>,
        /// When the run read the incident; security events after it are not covered by the
        /// report. `None` means the moment the outcome is stored.
        seen_until: Option<Timestamp>,
    },
    /// Sets the incident's verdict, for example `Fixed` once an action is verified. Works on
    /// resolved incidents too; publishes nothing.
    SetVerdict {
        /// Which incident.
        incident: IncidentId,
        /// The new verdict.
        verdict: Verdict,
    },
    /// Withdraws a stored `EXPECTED` verdict no person gave from a security incident: it
    /// becomes `ACTION_NEEDED` and the timeline says why. Does nothing for any other
    /// incident. Publishes nothing.
    RecapSecurityVerdict {
        /// Which incident.
        incident: IncidentId,
    },
    /// A follow-up question and its answer, for the timeline. Publishes nothing.
    RecordFollowUp {
        /// Which incident.
        incident: IncidentId,
        /// Who asked.
        asked_by: UserId,
        /// The question.
        question: String,
        /// The redacted answer.
        answer: String,
        /// When the question was asked, before the model ran; turns are replayed in this
        /// order even when two answers arrive out of order.
        asked_at: Timestamp,
        /// How many clear markers the timeline had when the request started. If it has
        /// more by the time this is recorded, a clear won the race and the answer is
        /// dropped.
        generation: u32,
    },
    /// The read tools a run called, for the timeline. Publishes nothing.
    RecordToolUse {
        /// Which incident.
        incident: IncidentId,
        /// `"triage"` or `"follow-up"`.
        during: String,
        /// The tool calls, in call order.
        tools: Vec<ToolUse>,
    },
    /// Forget the follow-up questions asked so far, so the model starts over. Works on
    /// resolved incidents too; publishes nothing.
    ClearFollowUps {
        /// Which incident.
        incident: IncidentId,
        /// Who asked for it.
        by: UserId,
    },
    /// A human looked at an incident found on a host's first scan and said it is a real
    /// problem; it stays an incident and leaves the list of findings waiting for review.
    /// Works on resolved incidents too; publishes nothing.
    ReviewFirstScan {
        /// Which incident.
        incident: IncidentId,
        /// Who decided.
        by: UserId,
    },
    /// The owner confirmed the link triage proposed: the incident follows its cause from now
    /// on and goes quiet.
    ConfirmLink {
        /// The incident that follows.
        incident: IncidentId,
        /// Who confirmed it.
        by: UserId,
        /// The owner's relation the confirmation stored, if the proposal carried one.
        relation: Option<domovoi_core::RelationId>,
    },
    /// The owner said an incident is not caused by the one it follows, or turned down the
    /// link triage proposed. It speaks for itself again and the pair is not linked again
    /// while it stays open.
    Unlink {
        /// The incident that follows, or would.
        incident: IncidentId,
        /// Who said so.
        by: UserId,
    },
}

/// Why a command was not carried out. Nothing was stored and nothing was published.
///
/// `Display` is for logs and may name ids; [`CommandError::person_text`] is what a person
/// is told, in chat or the web UI.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CommandError {
    /// No active incident (or, for triage, no incident at all) has that id.
    #[error("no such incident {0}")]
    UnknownIncident(IncidentId),
    /// The incident cannot make that change from its current status.
    #[error("{0}")]
    NotAllowed(String),
    /// The store failed; the command can be retried.
    #[error("store error: {0}")]
    Store(String),
    /// The incident manager has stopped.
    #[error("the incident manager is not running")]
    Unavailable,
}

impl CommandError {
    /// What to tell a person whose action was refused: plain words, no ids, no internal
    /// type names, and what they can do instead.
    #[must_use]
    pub fn person_text(&self) -> String {
        match self {
            Self::UnknownIncident(_) => {
                "That incident is not open any more; it may have resolved.".to_owned()
            }
            Self::NotAllowed(why) => why.clone(),
            Self::Store(_) => "Something went wrong; try again.".to_owned(),
            Self::Unavailable => {
                "The incident service is restarting; try again in a moment.".to_owned()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_person_is_told_never_names_ids_or_internals() {
        let id = IncidentId::new();
        for err in [
            CommandError::UnknownIncident(id),
            CommandError::Store("sqlite: disk I/O error".to_owned()),
            CommandError::Unavailable,
        ] {
            let text = err.person_text();
            assert!(!text.contains(&id.to_string()), "{text}");
            assert!(
                !text.contains("sqlite") && !text.contains("store error"),
                "{text}"
            );
        }
        assert_eq!(
            CommandError::NotAllowed("Already muted until 23:35 UTC.".to_owned()).person_text(),
            "Already muted until 23:35 UTC."
        );
    }
}
