//! A person's pick on a security event's confirmation question.
//!
//! "Yes" is a dismissal: it goes through the manager's dismissal, only for a caller whose
//! surface may dismiss incidents (the web), and the hub audits it as `incident.dismissed`.
//! Anywhere else, and for anything that no longer applies, a pick is a plain answer. "No"
//! records the answer and leaves the incident as it is.

use domovoi_core::{AnswerChoice, IncidentId, OperationStatus, StepId, StepIntent, StepOutcome};
use domovoi_engine::{CommandError, OwnerAnswerRef};

use super::limits::ANSWER_MAX;
use super::{OperationCommandError, OperationCommands};
use crate::services::Caller;

/// The longest note that goes with a pick, in characters.
pub const PICK_NOTE_MAX: usize = 500;
/// The longest reason a dismissal records, in characters.
const REASON_MAX: usize = 500;

/// What a pick did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickEffect {
    /// The incident was dismissed as expected with this reason.
    Dismissed {
        /// The incident.
        incident: IncidentId,
        /// The reason the dismissal recorded.
        reason: String,
    },
    /// The answer says the owner did not make the change; the incident stays.
    Escalated,
    /// The answer was recorded as a plain one: the surface may not dismiss.
    Recorded,
    /// The incident was closed already, so the answer changed nothing.
    Closed,
}

fn conflict(text: &str) -> OperationCommandError {
    OperationCommandError::Conflict(text.to_owned())
}

fn cut(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// The reason a "yes" records: who confirmed, and the note or else the question.
fn reason_of(who: &str, note: Option<&str>, question: &str) -> String {
    let said = note.unwrap_or(question);
    let head = format!("Confirmed by {who} in the investigation: \"");
    let room = REASON_MAX.saturating_sub(head.chars().count() + 1);
    format!("{head}{}\"", cut(said, room))
}

impl OperationCommands {
    /// Records `caller`'s pick on the open confirmation question `question` of `op`, with an
    /// optional note, and does what the pick decides. `who` is the name the dismissal's
    /// reason carries.
    pub async fn pick(
        &self,
        caller: &Caller,
        who: &str,
        op: domovoi_core::OperationId,
        question: StepId,
        choice: AnswerChoice,
        note: &str,
    ) -> Result<PickEffect, OperationCommandError> {
        let handle = self.handle()?;
        let note = note.trim();
        if note.chars().count() > PICK_NOTE_MAX {
            return Err(OperationCommandError::Invalid(format!(
                "the note must have at most {PICK_NOTE_MAX} characters"
            )));
        }
        let snapshot = self
            .repo
            .load(op)
            .await
            .map_err(|e| {
                OperationCommandError::Operation(domovoi_engine::operations::OperationError::Store(
                    e.to_string(),
                ))
            })?
            .ok_or(OperationCommandError::NotFound)?;
        let step = snapshot
            .step(question)
            .ok_or(OperationCommandError::NotFound)?;
        let StepIntent::ConfirmQuestion { text: asked, .. } = &step.step.intent else {
            return Err(conflict("that question has no yes or no answer"));
        };
        if step.progress.outcome != StepOutcome::Pending {
            return Err(conflict("this question is not waiting for an answer"));
        }
        let status = &snapshot.operation.status;
        if status.is_terminal() {
            return Err(conflict("the operation has already finished"));
        }
        if matches!(status, OperationStatus::Paused { .. }) {
            return Err(conflict(
                "the operation is paused; resume it before answering",
            ));
        }
        let note = (!note.is_empty()).then(|| self.redactor.redact(note));
        let note = note.as_deref();
        let incident = snapshot.incidents.first().copied();
        let answer = OwnerAnswerRef {
            operation: op,
            question,
            note: note.map(str::to_owned),
        };
        // A surface that may not dismiss answers in words, as chat always did.
        if choice == AnswerChoice::Yes && !caller.may_dismiss() {
            let words = match note {
                Some(note) => format!("{}: {note}", choice.words()),
                None => choice.words().to_owned(),
            };
            handle
                .answer(op, question, cut(&words, ANSWER_MAX), caller.actor())
                .await
                .map_err(OperationCommandError::Operation)?;
            return Ok(PickEffect::Recorded);
        }
        handle
            .answer_confirmation(op, question, choice, note, caller.actor())
            .await
            .map_err(OperationCommandError::Operation)?;
        let Some(incident) = incident else {
            return Ok(PickEffect::Closed);
        };
        let done = match choice {
            AnswerChoice::Yes => {
                let reason = reason_of(who, note, asked);
                self.manager
                    .confirm_by_owner(incident, caller.user(), reason.clone(), answer)
                    .await
                    .map(|()| PickEffect::Dismissed { incident, reason })
            }
            AnswerChoice::No => self
                .manager
                .deny_by_owner(incident, caller.user(), answer)
                .await
                .map(|()| PickEffect::Escalated),
        };
        match done {
            Ok(effect) => Ok(effect),
            // Dismissed or resolved some other way meanwhile: the question closes without
            // effect on the incident.
            Err(CommandError::UnknownIncident(_) | CommandError::NotAllowed(_)) => {
                Ok(PickEffect::Closed)
            }
            Err(other) => {
                tracing::warn!(%other, %incident, "could not record the pick on the incident");
                Ok(PickEffect::Closed)
            }
        }
    }
}
