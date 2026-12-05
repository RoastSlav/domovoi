//! The answers a person gives to an operation's questions, as the API shows and takes them.

use domovoi_core::OperationSnapshot;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// A question a person answered, with the answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct AnsweredQuestionDto {
    /// The question as asked, redacted.
    pub question: String,
    /// The answer as the model read it, redacted when it was stored.
    pub text: String,
    /// What the person picked on a confirmation question; absent for a written answer.
    pub choice: Option<AnswerPick>,
    /// When the answer was recorded.
    pub at: String,
}

impl AnsweredQuestionDto {
    /// The newest answered question of `snapshot`, if there is one.
    #[must_use]
    pub fn of(snapshot: &OperationSnapshot) -> Option<Self> {
        snapshot
            .edges
            .iter()
            .filter(|edge| edge.kind == domovoi_core::EdgeKind::Answers)
            .filter_map(|edge| {
                let note = snapshot.step(edge.from)?;
                let question = snapshot.step(edge.to)?;
                let (text, choice) = match &note.step.intent {
                    domovoi_core::StepIntent::Note { text, .. } => (text, None),
                    domovoi_core::StepIntent::ConfirmAnswer { text, choice, .. } => {
                        (text, Some(AnswerPick::from(*choice)))
                    }
                    _ => return None,
                };
                let asked = match &question.step.intent {
                    domovoi_core::StepIntent::Question { text, .. }
                    | domovoi_core::StepIntent::ConfirmQuestion { text, .. } => text,
                    _ => return None,
                };
                Some((
                    note.step.created_at,
                    Self {
                        question: asked.clone(),
                        text: text.clone(),
                        choice,
                        at: note.step.created_at.to_string(),
                    },
                ))
            })
            .max_by_key(|(at, _)| *at)
            .map(|(_, answer)| answer)
    }
}

/// What a person picks on a confirmation question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AnswerPick {
    /// "Yes, this was me."
    Yes,
    /// "No, I didn't do this."
    No,
}

impl From<domovoi_core::AnswerChoice> for AnswerPick {
    fn from(choice: domovoi_core::AnswerChoice) -> Self {
        match choice {
            domovoi_core::AnswerChoice::Yes => Self::Yes,
            domovoi_core::AnswerChoice::No => Self::No,
        }
    }
}

impl From<AnswerPick> for domovoi_core::AnswerChoice {
    fn from(pick: AnswerPick) -> Self {
        match pick {
            AnswerPick::Yes => Self::Yes,
            AnswerPick::No => Self::No,
        }
    }
}
