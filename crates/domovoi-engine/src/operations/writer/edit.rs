//! The writer's own changes to an execution row, applied to the loaded snapshot before the
//! decision runs.

use domovoi_core::{
    ApprovalChannel, ApprovalProvenance, Authorization, ExecutionError, JournalEpoch,
    OperationSnapshot, PlanBinding, StepId,
};
use jiff::Timestamp;

use crate::chat_token::chat_token_ok;
use crate::operations::decide::DecideError;
use crate::operations::error::OperationError;

/// A person's approval to record on an execution row.
pub(crate) struct AuthorizeEdit {
    pub(crate) step: StepId,
    pub(crate) authorization: Authorization,
    pub(crate) binding: PlanBinding,
    pub(crate) provenance: ApprovalProvenance,
    /// The chat token a chat approval must carry; a web approval ignores it.
    pub(crate) chat_token: Option<String>,
}

/// A policy permit to record on an execution row.
pub(crate) struct PolicyEdit {
    pub(crate) step: StepId,
    pub(crate) authorization: Authorization,
    pub(crate) decision: String,
}

/// A change to an execution row that is the writer's to make, not the decision's. Applied to
/// the loaded snapshot before `decide` runs, so `decide` sees the row as it will be stored.
pub(crate) enum Edit {
    /// No row changes.
    None,
    /// Records a person's approval on the row.
    Authorize(Box<AuthorizeEdit>),
    /// Records a policy permit on the row.
    AuthorizeByPolicy(Box<PolicyEdit>),
    /// Refuses the change unless the step's outstanding chat token matches. A chat denial
    /// carries one; the decision then clears it in the same commit.
    CheckChatToken(StepId, String),
    /// Records when the hub began waiting for the agent, once.
    Waiting(StepId),
    /// Records the journal epoch and time of the hand-off.
    Dispatched(StepId, JournalEpoch),
    /// Records when the result was recorded.
    Settled(StepId),
}

impl Edit {
    /// Applies the change to `snapshot`; returns the Execution steps whose row changed.
    pub(super) fn apply(
        &self,
        snapshot: &mut OperationSnapshot,
        now: Timestamp,
    ) -> Result<Vec<StepId>, OperationError> {
        let step = match self {
            Self::None => return Ok(Vec::new()),
            Self::Authorize(edit) => edit.step,
            Self::AuthorizeByPolicy(edit) => edit.step,
            Self::CheckChatToken(step, _) => *step,
            Self::Waiting(step) | Self::Dispatched(step, _) | Self::Settled(step) => *step,
        };
        let row = snapshot
            .executions
            .iter_mut()
            .find(|row| row.value.step == step)
            .ok_or(DecideError::UnknownStep(step))?;
        let record = &mut row.value;
        if let Self::CheckChatToken(_, token) = self {
            if !chat_token_ok(Some(token), record.chat_token_hash()) {
                return Err(OperationError::BadToken);
            }
            return Ok(Vec::new());
        }
        match self {
            Self::None | Self::CheckChatToken(..) => {}
            Self::Authorize(edit) => {
                // This edit is the human path. A policy permit enters only through its own
                // crate-private command, so a caller of the public handle can never use it.
                if edit.authorization.human_approval().is_none() {
                    return Err(ExecutionError::NotYetSupported.into());
                }
                let chat = edit
                    .authorization
                    .human_approval()
                    .is_some_and(|human| matches!(human.channel(), ApprovalChannel::Chat { .. }));
                if chat && !chat_token_ok(edit.chat_token.as_deref(), record.chat_token_hash()) {
                    return Err(OperationError::BadToken);
                }
                record.authorize(
                    edit.authorization.clone(),
                    edit.provenance.clone(),
                    &edit.binding,
                    now,
                )?;
                record.clear_chat_token_hash();
            }
            Self::AuthorizeByPolicy(edit) => {
                record.authorize_by_permit(&edit.authorization, edit.decision.clone(), now)?;
                record.clear_chat_token_hash();
            }
            Self::Waiting(_) => {
                if record.waiting_since.is_some() {
                    return Ok(Vec::new());
                }
                record.waiting_since = Some(now);
            }
            Self::Dispatched(_, epoch) => record.dispatched = Some((*epoch, now)),
            Self::Settled(_) => {
                if record.settled_at.is_none() {
                    record.settled_at = Some(now);
                }
            }
        }
        record.updated_at = now;
        Ok(vec![step])
    }
}
