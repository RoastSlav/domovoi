//! A host's firewall self-test: whether it is waiting, running, passed or failed, so the host
//! page and the capability lists can say why the firewall actions are off.

use axum::Json;
use axum::extract::{Path, State};
use domovoi_core::containment::{FirewallSelftestState, clock_text};
use serde::Serialize;
use utoipa::ToSchema;

use super::error::{ApiError, ErrorBody};
use super::{ApiState, Authed, host_named};

/// What the firewall self-test is doing on a host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct FirewallSelftestDto {
    /// `unknown` (offline, or an agent too old to say), `not_started`, `running`, `passed` or
    /// `failed`.
    pub state: String,
    /// When a running test started, as RFC 3339.
    pub since: Option<String>,
    /// When a finished test ran, as RFC 3339.
    pub at: Option<String>,
    /// `HH:MM` in UTC of `since` or `at`, for the sentence the helper itself says.
    pub clock: Option<String>,
    /// How many minutes the test usually takes.
    pub expected_minutes: u32,
    /// Why a failed test failed.
    pub reason: Option<String>,
}

fn dto(state: Option<&FirewallSelftestState>) -> FirewallSelftestDto {
    let mut out = FirewallSelftestDto {
        state: "unknown".to_owned(),
        since: None,
        at: None,
        clock: None,
        expected_minutes: domovoi_core::containment::EXPECTED_MINUTES,
        reason: None,
    };
    match state {
        None => {}
        Some(FirewallSelftestState::NotStarted) => "not_started".clone_into(&mut out.state),
        Some(FirewallSelftestState::Running {
            since,
            expected_minutes,
        }) => {
            "running".clone_into(&mut out.state);
            out.since = Some(since.to_string());
            out.clock = Some(clock_text(*since));
            out.expected_minutes = *expected_minutes;
        }
        Some(FirewallSelftestState::Passed { at }) => {
            "passed".clone_into(&mut out.state);
            out.at = Some(at.to_string());
            out.clock = Some(clock_text(*at));
        }
        Some(FirewallSelftestState::Failed { at, reason }) => {
            "failed".clone_into(&mut out.state);
            out.at = Some(at.to_string());
            out.clock = Some(clock_text(*at));
            out.reason = Some(reason.clone());
        }
    }
    out
}

/// What the firewall self-test is doing on host `name`, as its agent last said.
#[utoipa::path(
    get, path = "/api/v1/hosts/{name}/firewall-selftest", operation_id = "get_host_firewall_selftest", tag = "hosts",
    params(("name" = String, Path, description = "Host name")),
    responses(
        (status = 200, description = "The firewall self-test", body = FirewallSelftestDto),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 404, description = "No such host", body = ErrorBody),
    )
)]
pub(super) async fn show(
    State(state): State<ApiState>,
    _auth: Authed,
    Path(name): Path<String>,
) -> Result<Json<FirewallSelftestDto>, ApiError> {
    let host = host_named(&state, &name).await?;
    Ok(Json(dto(state
        .deps
        .agents
        .firewall_selftest(host.id)
        .as_ref())))
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;

    use super::*;

    #[test]
    fn each_state_reads_as_its_word_with_the_time_the_page_shows() {
        let at: Timestamp = "2026-11-28T12:04:10Z".parse().expect("timestamp");
        assert_eq!(dto(None).state, "unknown");
        assert_eq!(
            dto(Some(&FirewallSelftestState::NotStarted)).state,
            "not_started"
        );
        let running = dto(Some(&FirewallSelftestState::Running {
            since: at,
            expected_minutes: 2,
        }));
        assert_eq!(running.state, "running");
        assert_eq!(running.clock.as_deref(), Some("12:04"));
        assert_eq!(running.expected_minutes, 2);
        let failed = dto(Some(&FirewallSelftestState::Failed {
            at,
            reason: "x".to_owned(),
        }));
        assert_eq!(
            (failed.state.as_str(), failed.reason.as_deref()),
            ("failed", Some("x"))
        );
        assert_eq!(
            dto(Some(&FirewallSelftestState::Passed { at })).state,
            "passed"
        );
    }
}
