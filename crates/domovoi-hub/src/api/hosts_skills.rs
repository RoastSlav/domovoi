//! A host's skill catalogue: what its agent announced and what the packages add.

use axum::Json;
use axum::extract::{Path, State};
use domovoi_core::ports::CapabilityRegistry;

use super::dto_admin::{ParamDto, SkillDto, VerifyDto};
use super::error::{ApiError, ErrorBody};
use super::{ApiState, Authed, host_named};

/// The skills host `name`'s agent reported.
#[utoipa::path(
    get, path = "/api/v1/hosts/{name}/skills", operation_id = "list_skills", tag = "hosts",
    params(("name" = String, Path, description = "Host name")),
    responses(
        (status = 200, description = "The catalogue", body = Vec<SkillDto>),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 404, description = "No such host", body = ErrorBody),
    )
)]
pub(super) async fn skills(
    State(state): State<ApiState>,
    _auth: Authed,
    Path(name): Path<String>,
) -> Result<Json<Vec<SkillDto>>, ApiError> {
    let host = host_named(&state, &name).await?;
    let cannot_run: Option<String> = state
        .deps
        .capabilities
        .skills_cannot_run(host.id)
        .map(|reason| reason.describe().to_owned());
    let report = state.deps.agents.package_report(host.id).await;
    let package_states = &report.skills;
    let skills = state
        .deps
        .agents
        .skills(host.id)
        .into_iter()
        .map(|s| {
            let cannot_run = cannot_run.clone().or_else(|| {
                state
                    .deps
                    .capabilities
                    .skill_cannot_run(host.id, &s)
                    .map(|reason| reason.describe().to_owned())
            });
            SkillDto {
                name: s.name.to_string(),
                description: s.description.clone(),
                risk: serde_json::to_value(s.risk)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default(),
                params: s
                    .params
                    .iter()
                    .map(|p| ParamDto {
                        name: p.name.to_string(),
                        description: p.description.clone(),
                        required: p.required,
                        kind: serde_json::to_value(&p.kind).unwrap_or_default(),
                    })
                    .collect(),
                applies_to: s.applies_to.iter().map(ToString::to_string).collect(),
                timeout_secs: s.timeout.as_secs(),
                manifest_hash: s.manifest_hash.to_string(),
                verify: s.verify.map(|v| VerifyDto {
                    recheck: v.recheck,
                    delay_secs: v.delay.as_secs(),
                }),
                readme: s.readme,
                enabled: switch_on(&state, host.id, &s.name) && cannot_run.is_none(),
                available: cannot_run.is_none(),
                unavailable_reason: cannot_run.clone(),
                package: package_of(package_states, s.name.as_str()).map(|p| p.package.clone()),
                package_version: package_of(package_states, s.name.as_str())
                    .map(|p| p.version.clone()),
                package_enabled: package_of(package_states, s.name.as_str()).map(|_| true),
            }
        })
        .collect();
    let mut skills: Vec<SkillDto> = skills;
    // Skills of stored packages that cannot run: those nobody enabled, with the agent's
    // reason, and, while the agent is away, every one it last reported. Never available.
    for stored in package_states.iter().filter(|p| !p.enabled || !report.live) {
        if skills.iter().any(|skill| skill.name == stored.skill) {
            continue;
        }
        let reason = if report.live || !stored.enabled {
            stored.reason.clone()
        } else {
            Some(
                "the agent is not connected; when it last was, this package was enabled".to_owned(),
            )
        };
        skills.push(SkillDto {
            name: stored.skill.clone(),
            description: format!(
                "A skill of the package {} {}.",
                stored.package, stored.version
            ),
            risk: "unknown".to_owned(),
            params: Vec::new(),
            applies_to: Vec::new(),
            timeout_secs: 0,
            manifest_hash: String::new(),
            verify: None,
            readme: None,
            enabled: false,
            available: false,
            unavailable_reason: reason,
            package: Some(stored.package.clone()),
            package_version: Some(stored.version.clone()),
            package_enabled: Some(stored.enabled),
        });
    }
    Ok(Json(skills))
}

fn switch_on(state: &ApiState, host: domovoi_core::HostId, name: &domovoi_core::SkillName) -> bool {
    state
        .deps
        .capabilities
        .enabled(host, &domovoi_core::ContractId::skill(name))
}

fn package_of<'a>(
    states: &'a [domovoi_proto::messages::PackageSkillState],
    skill: &str,
) -> Option<&'a domovoi_proto::messages::PackageSkillState> {
    states.iter().find(|p| p.skill == skill && p.enabled)
}
