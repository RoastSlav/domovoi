//! The tail every step check shares: the execution budget, the run history and the planned step.

use std::collections::BTreeMap;

use domovoi_core::capability::{ContractVersion, TargetIdentity};
use domovoi_core::meta::PlanStepInput;
use domovoi_core::{ContractId, HostId, PinnedSubject};

use super::refusal::PlanRefusalCode as Code;
use super::scope::PlanScope;
use super::unit::UnitBinding;
use super::validate::{Fail, PlannedStep, REASON_MAX, RunKey, check_history, fail};

/// What a check proved about one step before the shared tail runs.
pub(super) struct Checked<'a> {
    /// The operation's pinned scope.
    pub(super) scope: &'a PlanScope,
    /// Steps staged earlier in this call.
    pub(super) staged: &'a [PlannedStep],
    /// Steps already accepted in this plan.
    pub(super) accepted: &'a [PlannedStep],
    /// The step as the model wrote it.
    pub(super) step: &'a PlanStepInput,
    /// The capability.
    pub(super) contract: &'a ContractId,
    /// The host.
    pub(super) host: HostId,
    /// The pinned subject the step matched.
    pub(super) subject: &'a PinnedSubject,
    /// Canonical string arguments.
    pub(super) args: BTreeMap<String, String>,
    /// The identity the resolver proved.
    pub(super) identity: TargetIdentity,
    /// An availability sentence worth telling the model.
    pub(super) note: Option<String>,
    /// What a `unit.restart` step is bound to; `None` otherwise.
    pub(super) unit: Option<UnitBinding>,
}

impl Checked<'_> {
    /// The execution budget, checks 11 to 13, then the planned step.
    pub(super) fn plan(self) -> Result<PlannedStep, Fail> {
        let Self {
            scope,
            staged,
            accepted,
            step,
            contract,
            host,
            subject,
            args,
            identity,
            note,
            unit,
        } = self;
        if let Some(left) = scope.executions_left
            && staged.len() + accepted.len() >= left as usize
        {
            return Err(fail(
                Code::BudgetSpent,
                "this operation has no execution budget left",
            ));
        }
        let key = RunKey {
            contract,
            host,
            check: &subject.check,
            target: subject.target.as_ref(),
            args: &args,
        };
        let retry_of = check_history(scope, staged, accepted, &key, step)?;
        Ok(PlannedStep {
            input: step.clone(),
            version: ContractVersion::new(1).map_err(|e| fail(Code::UnknownContract, e.reason))?,
            contract: contract.clone(),
            host,
            check: subject.check.clone(),
            target: subject.target.clone(),
            args,
            reason: step.reason.chars().take(REASON_MAX).collect::<String>(),
            identity,
            retry_of,
            note,
            unit,
        })
    }
}
