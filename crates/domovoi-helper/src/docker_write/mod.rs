//! `docker.write`: the one Docker change the helper makes, a container restart that a person
//! approved (ADR 0045).
//!
//! The group gates, the owner's rules and the budget live here and in [`restart`]. There is no
//! other Docker write: no stop, kill, remove, exec or create exists in the request type, and this
//! module builds no other argument vector.

mod restart;

use domovoi_config::HelperConfig;
use domovoi_core::helper::{
    CONTAINER_RESTART_SECS, HelperGroup, HelperRequest, HelperResponse, UnavailableReason,
};
use domovoi_core::identity::RefusalToken;
use domovoi_core::isolation::{PlatformRecordState, PlatformTier};
use domovoi_core::unit::UnitRefusal;
use jiff::SignedDuration;

pub use restart::{RestartEnv, check_rules, restart, restart_argv};

use crate::reads::limits;
use crate::serve::{ServeContext, read_platform_record};

/// Room on top of the command's own limit for the checks before and after it.
const DEADLINE_MARGIN_SECS: i64 = 5;

/// The tier gate for a container restart: the group must be configured, the platform record must
/// be sound and not blocked, and an untested platform needs the owner's per-host opt-in. The same
/// truth table as the unit restart's.
pub fn write_gate(
    config: &HelperConfig,
    state: PlatformRecordState,
    tier: PlatformTier,
) -> Result<(), UnavailableReason> {
    if !config
        .configured_groups()
        .contains(&HelperGroup::DockerWrite)
    {
        return Err(UnavailableReason::GroupDisabled);
    }
    domovoi_core::helper::write_tier_gate(state, tier, config.write_opt_in())
}

fn refused(refusal: &UnitRefusal) -> HelperResponse {
    HelperResponse::UnitRefused {
        token: refusal.token().to_owned(),
        detail: refusal
            .detail()
            .map(|d| limits::cut_utf8(&d, 200).to_owned()),
    }
}

/// Answers one `container_restart`. `peer_uid` is only logged.
pub async fn serve(
    request: &HelperRequest,
    ctx: &ServeContext,
    peer_uid: Option<u32>,
) -> HelperResponse {
    let HelperRequest::ContainerRestart { container } = request else {
        return HelperResponse::Unavailable {
            group: HelperGroup::DockerWrite,
            reason: UnavailableReason::NotImplemented,
        };
    };
    let Ok(config) = &ctx.config else {
        return HelperResponse::Refused {
            token: RefusalToken::HelperConfigInvalid,
        };
    };
    let (record_state, record) = read_platform_record(ctx.inspect.as_ref(), &ctx.dirs);
    let tier = record.map_or(PlatformTier::Blocked, |r| r.tier);
    if let Err(reason) = write_gate(config, record_state, tier) {
        tracing::info!(
            op = "container_restart",
            peer_uid,
            "container operation refused by the gate"
        );
        return HelperResponse::Unavailable {
            group: HelperGroup::DockerWrite,
            reason,
        };
    }
    let (Some(exec), Some(api)) = (ctx.executor.as_deref(), ctx.engine_api.as_deref()) else {
        return refused(&UnitRefusal::ReadFailed);
    };
    let env = RestartEnv {
        api,
        exec,
        inspect: ctx.inspect.as_ref(),
        clock: ctx.clock.as_ref(),
        state_dir: &ctx.dirs.helper_dir,
        config,
    };
    let limit = SignedDuration::from_secs(
        i64::try_from(CONTAINER_RESTART_SECS).unwrap_or(30) + DEADLINE_MARGIN_SECS,
    );
    let response = match limits::within(ctx.clock.as_ref(), limit, restart(&env, container)).await {
        None => refused(&UnitRefusal::RestartFailed),
        Some(Err(refusal)) => refused(&refusal),
        Some(Ok(outputs)) => HelperResponse::Outputs { outputs },
    };
    let outcome = match &response {
        HelperResponse::UnitRefused { token, .. } => token.as_str(),
        _ => "ok",
    };
    tracing::info!(
        op = "container_restart",
        outcome,
        peer_uid,
        "container operation served"
    );
    response
}
