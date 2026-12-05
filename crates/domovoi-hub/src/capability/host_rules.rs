//! Rows 11 and 12 of the availability table for the host's own words: the ceiling, the helper
//! and what it offers, and the container runtime; and where a skill would actually run.

use domovoi_core::capability::{
    Availability, CapabilityContract, EffectClass, ExecutionPath, NotAllowedOnHost, TargetKind,
    UnavailableReason, is_policy_only,
};
use domovoi_core::containment::FirewallSelftestState;
use domovoi_core::ports::{HelperState, HostWords, RunnerState};
use domovoi_core::{HostNeed, Risk, SkillSummary};

use super::ceiling::{CeilingParse, covers, parse_ceiling};

/// Row 11: whether the agent's ceiling covers a non-`Read` compiled contract. Skills are
/// not gated here: they run only on a person's approval.
pub(super) fn ceiling_allows(
    contract: &CapabilityContract,
    words: &HostWords,
) -> Result<(), Availability> {
    let absent = Availability::NotAllowedOnHost {
        reason: NotAllowedOnHost::CeilingAbsent,
    };
    match parse_ceiling(words.ceiling_summary.as_deref()) {
        CeilingParse::Absent | CeilingParse::Malformed { .. } => Err(absent),
        CeilingParse::Parsed(ceiling) if !ceiling.enabled => Err(absent),
        CeilingParse::Parsed(ceiling) if covers(&ceiling, &contract.id) => Ok(()),
        CeilingParse::Parsed(_) => Err(Availability::NotAllowedOnHost {
            reason: NotAllowedOnHost::CeilingEntryMissing,
        }),
    }
}

/// Why the helper on this host cannot serve `contract`, when it cannot: the helper failed, or it
/// does not offer the operation (a group is missing from `helper.toml`). `None` for a contract
/// that does not run through the helper and for one the helper offers. One function, so the
/// availability rows and the Limits tab say the same thing.
pub(crate) fn helper_refusal(
    contract: &CapabilityContract,
    words: &HostWords,
) -> Option<UnavailableReason> {
    if contract.execution != ExecutionPath::Helper {
        return None;
    }
    if words.helper == HelperState::Failed {
        return Some(UnavailableReason::HelperError);
    }
    // The helper offers an operation only when it says so: a read it serves, or a write whose
    // group is named and whose platform tier allows it.
    if matches!(contract.id.as_str(), "unit.identity" | "unit.restart")
        && !words.helper_ops.iter().any(|op| op == contract.id.as_str())
    {
        return Some(UnavailableReason::HelperSystemdGroupMissing);
    }
    if contract.id.as_str() == "container.restart"
        && !words.helper_ops.iter().any(|op| op == "container.restart")
    {
        return Some(UnavailableReason::HelperDockerGroupMissing);
    }
    // A containment contract needs the whole `nft` group: a block has three phases.
    if domovoi_core::containment::ops::is_containment_contract(contract.id.as_str())
        && !domovoi_core::containment::ops::offers_nft_group(&words.helper_ops)
    {
        return Some(UnavailableReason::HelperNftGroupMissing);
    }
    // The helper refuses a block until the leak self-test has passed. Say so up front, and only
    // for the firewall: every other helper operation is untouched. An agent that does not report
    // the state (`None`) is offered the actions as before.
    if domovoi_core::containment::ops::is_containment_contract(contract.id.as_str()) {
        match &words.firewall_selftest {
            Some(FirewallSelftestState::Passed { .. }) | None => {}
            Some(FirewallSelftestState::Failed { .. }) => {
                return Some(UnavailableReason::FirewallSelftestFailed);
            }
            Some(_) => return Some(UnavailableReason::FirewallSelftestPending),
        }
    }
    None
}

/// Whether the contract reads the container engine: one that targets a container, and the
/// two reads that list the host's containers and their events.
fn needs_container_runtime(contract: &CapabilityContract) -> bool {
    contract.target_kind == TargetKind::Container
        || matches!(contract.id.as_str(), "container.list" | "container.events")
}

/// `disk.smart_report` needs `smartctl` in the agent's own tool path, or a helper that serves
/// SMART reads. The agent reports what it did not find; an older agent reports nothing, and
/// then the read is offered as before.
fn smart_report_cannot_run(contract: &CapabilityContract, words: &HostWords) -> bool {
    contract.id.as_str() == "disk.smart_report"
        && words.missing_tools.iter().any(|tool| tool == "smartctl")
        && !(words.helper == HelperState::Ready
            && words
                .helper_ops
                .iter()
                .any(|op| op == "smart.read" || op == "smart_report"))
}

/// Rows 11 and 12 for a compiled contract: ceiling, helper, container runtime.
pub(super) fn host_allows(
    contract: &CapabilityContract,
    words: &HostWords,
) -> Result<(), Availability> {
    // The ceiling is the limit for unattended runs. A contract a person approves needs no
    // entry: the agent checks the ceiling only for a policy permit. Only a contract that runs
    // through policy alone (containment) is refused without one.
    if contract.effect != EffectClass::Read && is_policy_only(&contract.id) {
        ceiling_allows(contract, words)?;
    }
    if let Some(reason) = helper_refusal(contract, words) {
        return Err(Availability::Unavailable { reason });
    }
    if needs_container_runtime(contract) && !words.container_runtime {
        return Err(Availability::Unavailable {
            reason: UnavailableReason::ContainerRuntimeUnavailable,
        });
    }
    if smart_report_cannot_run(contract, words) {
        return Err(Availability::Unavailable {
            reason: UnavailableReason::SmartctlMissing,
        });
    }
    Ok(())
}

/// Row 12 for skills: a container agent is watch-only and refuses every skill, root or not; an
/// unprivileged agent with no usable runner has nowhere to run them.
pub(super) fn runner_refusal(words: &HostWords) -> Option<UnavailableReason> {
    if words.in_container {
        return Some(UnavailableReason::AgentInContainer);
    }
    if words.runs_as_root {
        // A root agent still runs skills through the legacy agent process, so the runner's
        // absence is a label on the row and never a refusal of a path that works.
        return None;
    }
    match words.runner {
        RunnerState::Ready => None,
        RunnerState::Absent => Some(UnavailableReason::SkillRunnerMissing),
        RunnerState::Unsupported => Some(UnavailableReason::SkillRunnerUnsupported),
        RunnerState::Failed => Some(UnavailableReason::SkillRunnerError),
        RunnerState::PlatformBlocked => Some(UnavailableReason::PlatformBlocked),
        RunnerState::PlatformUntested => Some(UnavailableReason::PlatformUntested),
    }
}

/// Why one skill cannot run where skills run on this host: no usable runner, a skill that
/// changes the host with no root to do it, or a declared need the runner sandbox hides.
pub(super) fn skill_refusal(
    words: &HostWords,
    summary: &SkillSummary,
) -> Option<UnavailableReason> {
    if let Some(reason) = runner_refusal(words) {
        return Some(reason);
    }
    if words.runs_as_root {
        return None;
    }
    // The skill runner's account is not root and has no way to switch user, so a write skill
    // would fail at run time with nothing to say why.
    if summary.risk != Risk::Read {
        return Some(UnavailableReason::WriteSkillNeedsRoot);
    }
    if let Some(need) = summary.hidden_needs.first() {
        return Some(match need {
            HostNeed::Services => UnavailableReason::SkillNeedsServices,
            HostNeed::Processes => UnavailableReason::SkillNeedsProcesses,
            HostNeed::Journal => UnavailableReason::SkillNeedsJournal,
            HostNeed::Hardware => UnavailableReason::SkillNeedsHardware,
            HostNeed::Files => UnavailableReason::SkillNeedsFiles,
        });
    }
    summary
        .agent_journal_unreadable
        .then_some(UnavailableReason::AgentJournalUnreadable)
}
