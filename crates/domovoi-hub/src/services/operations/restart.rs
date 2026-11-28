//! Approving a unit or container restart (ADR 0045): a signed-in person's password and the
//! target's name typed out, bound to the full plan hash. Chat has no way in, and neither does a
//! policy: the engine refuses any other authorization of these contracts.

use domovoi_core::{ContractId, OperationId, PlanBinding, StepId};

use super::{OperationCommandError, OperationCommands};
use crate::auth::AuthError;
use crate::auth::approval::web_restart_authorization;
use crate::services::{Caller, StepUp, Surface};

/// Whether `contract` is a restart that is approved here and not as a skill.
pub(super) fn is_restart(contract: &ContractId) -> bool {
    matches!(contract.as_str(), "unit.restart" | "container.restart")
}

impl OperationCommands {
    /// Approves a proposed unit or container restart for the signed-in person.
    ///
    /// # Errors
    /// [`OperationCommandError::WebOnly`] for chat, `Conflict` when the step is not a restart,
    /// `TypedConfirmationRequired` when the typed text is not the target's name, the password
    /// errors, or what the writer answered (a changed plan hash, an expired window).
    pub async fn approve_restart(
        &self,
        caller: &Caller,
        op: OperationId,
        step: StepId,
        binding: PlanBinding,
        confirm_text: Option<&str>,
        proof: StepUp<'_>,
    ) -> Result<(), OperationCommandError> {
        let Surface::Web { session_hash } = caller.surface() else {
            return Err(OperationCommandError::WebOnly);
        };
        let snapshot = self.snapshot(op).await?;
        let row = Self::execution(&snapshot, step)?;
        if !is_restart(&row.contract) {
            return Err(OperationCommandError::Conflict(
                "this step is not a restart".to_owned(),
            ));
        }
        let name = row
            .args
            .get("container")
            .or_else(|| row.args.get("unit"))
            .map(String::as_str);
        if name.is_none() || confirm_text != name {
            return Err(OperationCommandError::TypedConfirmationRequired);
        }
        let Some(password) = proof.password else {
            return Err(OperationCommandError::PasswordRequired);
        };
        match self
            .auth
            .confirm_password(proof.ip, caller.user(), password)
            .await
        {
            Ok(()) => {}
            Err(AuthError::LockedOut { retry_after_secs }) => {
                return Err(OperationCommandError::TooMany { retry_after_secs });
            }
            Err(_) => return Err(OperationCommandError::BadPassword),
        }
        let (authorization, provenance) =
            web_restart_authorization(caller.user(), session_hash, self.clock.now());
        self.authorize_prepared(op, step, authorization, binding, provenance)
            .await
    }
}
