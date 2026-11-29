//! The checks of a `container.restart` step: the name, the engine's proof of the container's full
//! id, the pinned subject, availability, the budget and the history. A refusal names its token
//! and sentence so the model can say why. The step is only ever a proposal for a person to
//! approve: nothing here starts it.

use domovoi_core::capability::{ContractVersion, container_id_of, validate_container_name};
use domovoi_core::meta::{PlanInput, PlanStepInput};
use domovoi_core::unit::keys;
use domovoi_core::{ContractId, HostId, PinnedSubject, TargetQuery};

use super::refusal::PlanRefusalCode as Code;
use super::resolve::map_error;
use super::scope::PlanScope;
use super::validate::{
    Fail, PlanValidator, PlannedStep, REASON_MAX, RunKey, check_history, fail, plain,
};

impl PlanValidator<'_> {
    /// The checks of a `container.restart` step.
    pub(super) async fn check_container(
        &self,
        scope: &PlanScope,
        staged: &[PlannedStep],
        accepted: &[PlannedStep],
        step: &PlanStepInput,
        host: HostId,
        id: &ContractId,
    ) -> Result<PlannedStep, Fail> {
        let args = PlanInput::canonical_args(step);
        let typed = match (args.len(), args.get(keys::ARG_CONTAINER)) {
            (1, Some(typed)) => typed.clone(),
            _ => {
                return Err(fail(
                    Code::BadArguments,
                    "bad arguments: container.restart takes exactly one argument, `container`",
                ));
            }
        };
        let name = validate_container_name(&typed)
            .map_err(|error| fail(Code::TargetInvalid, error.reason))?;
        let resolved = self
            .resolver
            .resolve(TargetQuery::Container { host, name })
            .await
            .map_err(|error| plain(map_error(&error, &typed)))?;
        let full_id = container_id_of(&resolved.identity)
            .map(|found| found.to_string())
            .unwrap_or_default();
        let subject = pick_container_subject(scope, host, step, &typed, &full_id)?;
        let note = self.availability(host, id).await?;
        if let Some(left) = scope.executions_left
            && staged.len() + accepted.len() >= left as usize
        {
            return Err(fail(
                Code::BudgetSpent,
                "this operation has no execution budget left",
            ));
        }
        let key = RunKey {
            contract: id,
            host,
            check: &subject.check,
            target: subject.target.as_ref(),
            args: &args,
        };
        let retry_of = check_history(scope, staged, accepted, &key, step)?;
        Ok(PlannedStep {
            input: step.clone(),
            version: ContractVersion::new(1).map_err(|e| fail(Code::UnknownContract, e.reason))?,
            contract: id.clone(),
            host,
            check: subject.check.clone(),
            target: subject.target.clone(),
            args,
            reason: step.reason.chars().take(REASON_MAX).collect::<String>(),
            identity: resolved.identity,
            retry_of,
            note,
            unit: None,
        })
    }
}

/// Check 6 for a container: the pinned subject is the one whose target is the typed name or the
/// full id the engine proved, so a container named by its id still finds its subject.
fn pick_container_subject<'a>(
    scope: &'a PlanScope,
    host: HostId,
    step: &PlanStepInput,
    typed: &str,
    full_id: &str,
) -> Result<&'a PinnedSubject, Fail> {
    if let Some(given) = &step.target
        && given != typed
        && given != full_id
    {
        return Err(fail(
            Code::TargetMismatch,
            format!("target `{given}` does not match the container `{typed}`"),
        ));
    }
    scope
        .pinned
        .iter()
        .filter(|subject| subject.host == host)
        .find(|subject| {
            subject
                .target
                .as_ref()
                .is_some_and(|key| key.as_str() == typed || key.as_str() == full_id)
        })
        .ok_or_else(|| {
            fail(
                Code::TargetMismatch,
                format!("`{typed}` is not a target of this investigation"),
            )
        })
}
